//! The remapping log while its window is open: what has been read of
//! the service's journal ([`crate::journal`]) and where reading it
//! stands. Drawing it is the interface's (`adwaita::side`).

use std::collections::VecDeque;

use crate::journal::{self, End, Entry, Event};

/// Most entries kept, and drawn: as many as the backlog, the oldest
/// giving way as new ones arrive. Every update draws the window anew,
/// so this bounds what an open log adds to it.
const KEEP: usize = journal::BACKLOG;

/// Most of journalctl's notices kept: the latest say what matters.
const NOTICES: usize = 3;

/// Where reading the log stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reading {
    /// journalctl is starting, and nothing has come of it yet.
    Starting,
    /// Entries arrive as they are written.
    Following,
    /// Following stopped.
    Ended(End),
}

/// The log window while it is open.
#[derive(Clone, Debug)]
pub struct LogWindow {
    /// What has been read, oldest first.
    entries: VecDeque<Entry>,
    pub reading: Reading,
    /// What journalctl said about itself, latest last.
    pub notices: Vec<String>,
    /// Attempts at reading the log so far: "Try again" starts afresh.
    pub attempt: u64,
    /// Whether the list is scrolled to its end, where it stays as new
    /// entries arrive. Scrolled back, it stays where it was.
    pub at_end: bool,
    /// The entries were just copied, which the Copy button
    /// acknowledges for a moment.
    pub copied: bool,
    /// Copies made so far, so only the latest one's acknowledgment
    /// ends it.
    copies: u64,
}

/// How something being followed is doing, for the color of its dot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Health {
    /// Nothing has come of it yet.
    Waiting,
    Good,
    Stopped,
}

/// What stands above the entries: what is in the way of following the
/// log, or what journalctl said about itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Banner {
    /// What went wrong, when something did; without it the banner only
    /// repeats journalctl's notices.
    pub title: Option<&'static str>,
    /// Whether journalctl's notices ([`LogWindow::notices`]) are shown.
    pub notices: bool,
    /// What to say under them: each line, and whether it is fine print.
    pub lines: Vec<(String, bool)>,
}

impl LogWindow {
    /// Whether the log is being followed, in a word or two.
    pub fn status(&self) -> (Health, &'static str) {
        match self.reading {
            Reading::Starting => (Health::Waiting, "Reading the log…"),
            Reading::Following => (Health::Good, "Following live"),
            Reading::Ended(_) => (Health::Stopped, "Stopped"),
        }
    }

    /// What stands above the entries, if anything does. With a title,
    /// it comes with the offer to try again.
    pub fn banner(&self) -> Option<Banner> {
        let plain = |text: String| vec![(text, false)];
        match &self.reading {
            Reading::Ended(End::Missing) => Some(Banner {
                title: Some("The log can't be read"),
                notices: false,
                lines: plain(
                    "Keyloom reads the log with journalctl, which isn't installed on this system."
                        .to_owned(),
                ),
            }),
            Reading::Ended(End::NotStarted(reason)) => Some(Banner {
                title: Some("The log can't be read"),
                notices: false,
                lines: plain(format!("journalctl could not be started: {reason}")),
            }),
            Reading::Ended(End::Exited(code)) => {
                let mut lines = Vec::with_capacity(2);
                if self.notices.is_empty() {
                    lines.push((
                        match code {
                            Some(code) => format!("journalctl stopped with status {code}."),
                            None => "journalctl was stopped.".to_owned(),
                        },
                        false,
                    ));
                }
                lines.push((
                    format!(
                        "Where the journal is kept only in memory, reading it usually takes \
                         membership in the systemd-journal group. In a terminal: {}",
                        journal::terminal_command()
                    ),
                    true,
                ));
                Some(Banner {
                    title: Some("The log stopped updating"),
                    notices: !self.notices.is_empty(),
                    lines,
                })
            }
            Reading::Starting | Reading::Following if !self.notices.is_empty() => Some(Banner {
                title: None,
                notices: true,
                lines: Vec::new(),
            }),
            Reading::Starting | Reading::Following => None,
        }
    }

    /// What the list says with nothing to draw: a title, which may be
    /// empty (the banner then says why), and a line under it.
    pub fn standing_in(&self) -> (&'static str, Option<&'static str>) {
        match self.reading {
            Reading::Starting => ("Reading the log…", None),
            Reading::Ended(_) => ("", None),
            Reading::Following => (
                "Nothing logged yet",
                Some("Lines appear here as the remapping service writes them."),
            ),
        }
    }

    /// What says older entries were left out.
    pub fn earlier_note() -> String {
        format!(
            "Older entries are left out here; {} shows them all.",
            journal::terminal_command()
        )
    }

    /// What has been read and is kept, oldest first.
    pub fn entries(&self) -> &VecDeque<Entry> {
        &self.entries
    }

    pub fn new() -> Self {
        Self {
            entries: VecDeque::new(),
            reading: Reading::Starting,
            notices: Vec::new(),
            attempt: 0,
            at_end: true,
            copied: false,
            copies: 0,
        }
    }

    /// Take in what following the log reported. Returns whether new
    /// entries arrived.
    pub fn receive(&mut self, event: Event) -> bool {
        match event {
            Event::Following => {
                self.reading = Reading::Following;
                false
            }
            Event::Entries(entries) => {
                self.reading = Reading::Following;
                self.entries.extend(entries);
                let excess = self.entries.len().saturating_sub(KEEP);
                self.entries.drain(..excess);
                true
            }
            Event::Notice(notice) => {
                self.notices.push(notice);
                let excess = self.notices.len().saturating_sub(NOTICES);
                self.notices.drain(..excess);
                false
            }
            Event::Ended(end) => {
                self.reading = Reading::Ended(end);
                false
            }
        }
    }

    /// Start reading the log afresh.
    pub fn retry(&mut self) {
        self.entries.clear();
        self.notices.clear();
        self.reading = Reading::Starting;
        self.attempt += 1;
        self.at_end = true;
    }

    /// Count a copy, returning its number for the acknowledgment to end.
    pub fn copy(&mut self) -> u64 {
        self.copies += 1;
        self.copied = true;
        self.copies
    }

    /// End the acknowledgment of copy number `copy`, unless another
    /// copy came after it.
    pub fn copy_shown(&mut self, copy: u64) {
        if self.copies == copy {
            self.copied = false;
        }
    }

    /// Whether older entries are left out. Holding as many as it keeps,
    /// the window has either let the oldest go as new ones came, or
    /// read a backlog that stopped short of the journal's start (unless
    /// the journal held exactly that many).
    pub fn has_earlier(&self) -> bool {
        self.entries.len() >= KEEP
    }

    /// The entries, as the plain text Copy puts on the clipboard.
    pub fn text(&self) -> String {
        self.entries
            .iter()
            .map(|entry| entry.to_line() + "\n")
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;
    use crate::journal::Source;

    /// An entry from xremap in `run`, at `hour`:`minute` on October 2.
    fn entry(text: &str, run: &str, hour: i8, minute: i8) -> Entry {
        let at = date(2026, 10, 2).at(hour, minute, 0, 0);
        Entry {
            at,
            clock: format!("{hour:02}:{minute:02}:00"),
            text: text.to_owned(),
            writer: "xremap".to_owned(),
            source: Source::Remapper,
            priority: 6,
            run: Some(run.to_owned()),
        }
    }

    fn open() -> LogWindow {
        LogWindow::new()
    }

    #[test]
    fn the_log_starts_reading_scrolled_to_its_end() {
        let log = open();

        assert_eq!(log.reading, Reading::Starting);
        assert!(log.at_end);
        assert!(log.entries.is_empty());
        assert!(!log.has_earlier());
    }

    #[test]
    fn entries_arrive_in_order_and_mean_the_log_is_followed() {
        let mut log = open();

        assert!(log.receive(Event::Entries(vec![entry("one", "a", 9, 0)])));
        assert!(log.receive(Event::Entries(vec![entry("two", "a", 9, 1)])));

        assert_eq!(log.reading, Reading::Following);
        let texts: Vec<&str> = log.entries.iter().map(|e| e.text.as_str()).collect();
        assert_eq!(texts, ["one", "two"]);
    }

    #[test]
    fn a_quiet_log_is_followed_with_nothing_to_show() {
        let mut log = open();

        assert!(!log.receive(Event::Following));

        assert_eq!(log.reading, Reading::Following);
        assert!(log.entries.is_empty());
    }

    #[test]
    fn the_oldest_entries_give_way_beyond_what_is_kept() {
        let mut log = open();
        let many: Vec<Entry> = (0..KEEP + 5)
            .map(|n| entry(&n.to_string(), "a", 9, 0))
            .collect();

        log.receive(Event::Entries(many));

        assert_eq!(log.entries.len(), KEEP);
        assert_eq!(log.entries.front().map(|e| e.text.as_str()), Some("5"));
        assert_eq!(
            log.entries.back().map(|e| e.text.clone()),
            Some((KEEP + 4).to_string())
        );
        assert!(log.has_earlier(), "the window says older ones are left out");
    }

    #[test]
    fn the_copied_text_is_one_line_per_entry() {
        let mut log = open();
        log.receive(Event::Entries(vec![
            entry("one", "a", 9, 0),
            entry("two", "b", 9, 5),
        ]));

        assert_eq!(
            log.text(),
            "2026-10-02 09:00:00 xremap: one\n2026-10-02 09:05:00 xremap: two\n"
        );
    }

    #[test]
    fn notices_keep_the_latest_few_and_the_end_is_remembered() {
        let mut log = open();
        for n in 0..5 {
            log.receive(Event::Notice(format!("notice {n}")));
        }
        log.receive(Event::Ended(End::Exited(Some(1))));

        assert_eq!(log.notices, ["notice 2", "notice 3", "notice 4"]);
        assert_eq!(log.reading, Reading::Ended(End::Exited(Some(1))));
    }

    #[test]
    fn trying_again_starts_afresh() {
        let mut log = open();
        log.receive(Event::Entries(vec![entry("one", "a", 9, 0)]));
        log.receive(Event::Notice("a warning".to_owned()));
        log.receive(Event::Ended(End::Exited(Some(1))));
        log.at_end = false;

        log.retry();

        assert_eq!(log.attempt, 1, "a new attempt follows the log anew");
        assert_eq!(log.reading, Reading::Starting);
        assert!(log.entries.is_empty() && log.notices.is_empty());
        assert!(log.at_end);
    }

    #[test]
    fn only_the_latest_copy_ends_the_acknowledgment() {
        let mut log = open();

        let first = log.copy();
        let second = log.copy();
        log.copy_shown(first);
        assert!(log.copied);
        log.copy_shown(second);
        assert!(!log.copied);
    }
}
