//! What first-run setup and its undoing say about the system: for each
//! step, where it stands, what the page's one button does, and how to
//! do it by hand. It is words and choices only, worked out from what
//! the checks found ([`Facts`]); whichever interface draws the pages
//! lays them out.

use std::path::Path;

use super::{Message, Removal, Setup, SetupPage};
use crate::install;
use crate::removal::{self, Plan};
use crate::service;
use crate::session::Desktop;
use crate::setup::{
    ActionError, AppMatching, Facts, GroupCheck, INPUT_GROUP, RULES_PATH, Step, UINPUT,
    UinputCheck, UnitCheck, XREMAP_GNOME_EXTENSION_URL, XREMAP_NO_SUDO_URL, XREMAP_URL,
    XremapAction, XremapCheck, uinput_commands,
};

/// How a step stands, for the color of its dot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepTone {
    /// The checks have not landed yet.
    Unknown,
    /// Green: the step is in order.
    Ok,
    /// Amber: the step has something to do, or waits for a new login.
    Attention,
    /// Red: the step cannot be fixed from here.
    Blocked,
}

/// Every page of setup, for the progress dots.
pub const SETUP_PAGES: usize = Step::ALL.len() + 2;

/// What a setup step's page says about the system.
pub struct StepView {
    pub tone: StepTone,
    /// One-line state, also used by the summary.
    pub status: String,
    pub title: String,
    /// A sentence or two under the state.
    pub body: Body,
    /// What the page's main button does.
    pub next: Next,
    /// A second way on beside the main button that leaves the system as
    /// it is, for a page that puts a choice to the user.
    pub keep: Option<&'static str>,
    /// What "Show details" reveals.
    pub details: Details,
}

/// What a setup page's main button does. Each page has exactly one, so
/// the obvious way forward is also the one that gets the step done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// Nothing is known yet.
    Wait,
    /// Carry out the step's fix, and move on once it has worked. Fixes
    /// that need the administrator bring up the desktop's own password
    /// prompt.
    Fix {
        label: &'static str,
        /// The label while the fix runs.
        working: &'static str,
    },
    /// Look at the system again, once the user has changed it by hand.
    Recheck,
    /// Another step has to come first.
    Visit(Step, &'static str),
    /// Nothing is left to do here, or nothing Keyloom can do: move on.
    Continue,
}

/// A fix, as a page's main button.
pub const fn fix(label: &'static str, working: &'static str) -> Next {
    Next::Fix { label, working }
}

/// What a fix that asks for a password shows while the prompt is up.
pub const APPROVAL: &str = "Waiting for approval…";

/// Prose with at most one phrase that opens a web page.
#[derive(Default)]
pub enum Body {
    #[default]
    None,
    Plain(String),
    Linked {
        before: String,
        link: &'static str,
        url: &'static str,
        after: String,
    },
}

pub fn plain(text: impl Into<String>) -> Body {
    Body::Plain(text.into())
}

pub fn linked(
    before: impl Into<String>,
    link: &'static str,
    url: &'static str,
    after: impl Into<String>,
) -> Body {
    Body::Linked {
        before: before.into(),
        link,
        url,
        after: after.into(),
    }
}

/// What a step's details say: what the step changes or found, and how
/// to do it by hand, for those who want to.
#[derive(Default)]
pub struct Details {
    pub about: Body,
    /// Commands or a file to copy, or facts to read, in monospace.
    pub text: Option<String>,
    /// Whether `text` is meant to be copied and used.
    pub copyable: bool,
    /// Whether the details offer to save the service file, which the
    /// commands for turning it on by hand need in place first.
    pub saves_service: bool,
}

impl Details {
    pub fn about(about: Body) -> Self {
        Self {
            about,
            ..Self::default()
        }
    }

    /// Paths, versions, and states, to read.
    pub fn facts(mut self, text: impl Into<String>) -> Self {
        self.text = Some(text.into());
        self.copyable = false;
        self
    }

    /// Commands (or a file) to copy.
    pub fn commands(mut self, text: impl Into<String>) -> Self {
        self.text = Some(text.into());
        self.copyable = true;
        self
    }

    pub fn is_empty(&self) -> bool {
        matches!(self.about, Body::None) && self.text.is_none()
    }
}

/// The step's name in the summary.
pub fn step_name(step: Step) -> &'static str {
    match step {
        Step::Xremap => "xremap",
        Step::InputGroup => "Keyboard access",
        Step::Uinput => "Virtual keyboard",
        Step::Service => "Remapping",
    }
}

/// A step before the checks have landed.
pub fn checking(step: Step) -> StepView {
    StepView {
        tone: StepTone::Unknown,
        status: "Checking…".to_owned(),
        title: step_name(step).to_owned(),
        body: plain("Keyloom is looking at how this system is set up."),
        next: Next::Wait,
        keep: None,
        details: Details::default(),
    }
}

/// What the page for one step says, given what the checks found.
pub fn step_view(facts: &Facts, step: Step) -> StepView {
    match step {
        Step::Xremap => xremap_view(facts),
        Step::InputGroup => group_view(facts),
        Step::Uinput => uinput_view(facts),
        Step::Service => service_view(facts),
    }
}

/// A path or name as one shell word, quoted only when it needs to be.
pub fn shell_word(word: &str) -> String {
    let plain = !word.is_empty()
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-+:@%=,~$".contains(c));
    if plain {
        word.to_owned()
    } else {
        format!("'{}'", word.replace('\'', r"'\''"))
    }
}

pub fn xremap_view(facts: &Facts) -> StepView {
    match &facts.xremap {
        XremapCheck::Found {
            path,
            version,
            desktops,
            managed,
        } => {
            let mut detail = format!("Binary: {}", path.display());
            match (version, managed) {
                (Some(version), true) => {
                    detail.push_str(&format!("\nVersion: {version} (installed by Keyloom)"));
                }
                (Some(version), false) => detail.push_str(&format!("\nVersion: {version}")),
                (None, true) => detail.push_str("\nInstalled by Keyloom"),
                (None, false) => {}
            }
            detail.push_str(&format!("\nDesktop: {}", session_label(facts)));
            if let Some(desktops) = desktops {
                detail.push_str(&format!("\nCan ask: {}", desktop_list(desktops)));
            }
            if facts.xremap_action() == Some(XremapAction::Update) {
                if let Some(asset) = install::asset() {
                    detail.push_str(&format!(
                        "\nDownload: {}\nSHA-256: {}",
                        asset.url, asset.sha256
                    ));
                }
                return StepView {
                    tone: StepTone::Attention,
                    status: "Update available".to_owned(),
                    title: "Update xremap".to_owned(),
                    body: plain(format!(
                        "Keyloom now uses xremap {}. Updating replaces the copy Keyloom \
                         installed and restarts remapping.",
                        install::RELEASE
                    )),
                    next: fix("Update xremap", "Updating…"),
                    keep: None,
                    details: Details::about(plain(
                        "Keyloom only ever updates the copy it installed itself; xremap from \
                         your distribution is left alone.",
                    ))
                    .facts(detail),
                };
            }
            StepView {
                tone: StepTone::Ok,
                status: "Installed".to_owned(),
                title: "xremap is installed".to_owned(),
                body: matching_note(facts),
                next: Next::Continue,
                keep: None,
                details: Details::about(matching_detail(facts)).facts(detail),
            }
        }
        XremapCheck::Missing => match (facts.xremap_action(), install::asset()) {
            (Some(XremapAction::Download), Some(asset)) => {
                let destination = install::managed_path()
                    .map_or_else(String::new, |path| path.display().to_string());
                StepView {
                    tone: StepTone::Attention,
                    status: "Not installed".to_owned(),
                    title: "Install xremap".to_owned(),
                    body: plain(
                        "Keyloom remaps keys with xremap, a small open-source tool. Keyloom \
                         installs it just for you, so no password is needed.",
                    ),
                    next: fix("Install xremap", "Installing…"),
                    keep: None,
                    details: Details::about(linked(
                        format!(
                            "Keyloom downloads xremap {} from the project's releases on \
                             GitHub, makes sure it is the exact file Keyloom expects, and \
                             installs it in your home folder. To install xremap yourself \
                             instead, use your distribution's package or the ",
                            asset.version
                        ),
                        "xremap project page",
                        XREMAP_URL,
                        ", then check again.",
                    ))
                    .facts(format!(
                        "Download: {}\nSHA-256: {}\nInstalls to: {destination}",
                        asset.url, asset.sha256
                    )),
                }
            }
            _ => StepView {
                tone: StepTone::Blocked,
                status: "Not installed".to_owned(),
                title: "Install xremap".to_owned(),
                body: linked(
                    "Keyloom remaps keys with xremap, but can't install it on this system. \
                     Install it from your distribution's packages or the ",
                    "xremap project page",
                    XREMAP_URL,
                    ", then check again.",
                ),
                next: Next::Recheck,
                keep: None,
                details: Details::about(plain(format!(
                    "Keyloom looked for xremap on your PATH and in ~/.local/bin. {}",
                    if install::asset().is_none() {
                        format!(
                            "It has no xremap download for this processor ({}).",
                            std::env::consts::ARCH
                        )
                    } else {
                        "It couldn't find your home folder to install xremap into.".to_owned()
                    }
                ))),
            },
        },
    }
}

/// The session as the details name it.
pub fn session_label(facts: &Facts) -> String {
    let desktop = facts
        .session
        .desktop
        .map_or("not recognized", Desktop::label);
    let server = if facts.session.x11 { "X11" } else { "Wayland" };
    format!("{desktop} ({server} session)")
}

/// Desktops by name, comma-separated.
pub fn desktop_list(desktops: &[Desktop]) -> String {
    if desktops.is_empty() {
        return "no desktop".to_owned();
    }
    desktops
        .iter()
        .map(|desktop| desktop.label())
        .collect::<Vec<_>>()
        .join(", ")
}

/// What application-specific remaps need here, when it takes more than
/// setup does: xremap's extension on GNOME's Wayland session, or a build
/// that can ask this desktop which window is in front.
pub fn matching_note(facts: &Facts) -> Body {
    match facts.app_matching() {
        AppMatching::Supported(Desktop::Gnome) if !facts.session.x11 => linked(
            "Application-specific remaps on GNOME also need xremap's ",
            "GNOME Shell extension",
            XREMAP_GNOME_EXTENSION_URL,
            ", installed and turned on.",
        ),
        AppMatching::Unsupported { desktop, .. } => plain(format!(
            "This xremap can't tell which application is in front on {}, so \
             application-specific remaps won't work here.",
            desktop.label()
        )),
        AppMatching::NotInstalled
        | AppMatching::Supported(_)
        | AppMatching::Unreported
        | AppMatching::UnknownDesktop => Body::None,
    }
}

/// What the details add about application-specific remaps.
pub fn matching_detail(facts: &Facts) -> Body {
    match facts.app_matching() {
        AppMatching::Supported(desktop) => plain(format!(
            "This build can tell which window is in front on {}, which \
             application-specific remaps depend on.",
            desktop.label()
        )),
        AppMatching::Unsupported { supports, .. } => linked(
            if supports.is_empty() {
                "This build can't ask any desktop which window is in front. The full build \
                 from the "
                    .to_owned()
            } else {
                format!(
                    "This build can only ask {} which window is in front. The full build \
                     from the ",
                    desktop_list(&supports)
                )
            },
            "xremap project page",
            XREMAP_URL,
            " can ask every desktop.",
        ),
        AppMatching::Unreported => plain(
            "This xremap doesn't list the desktops it can ask (newer releases do), so \
             application-specific remaps depend on its build matching this desktop.",
        ),
        AppMatching::UnknownDesktop => plain(
            "Keyloom couldn't tell which desktop this is, so xremap picks on its own how to \
             ask which window is in front.",
        ),
        AppMatching::NotInstalled => Body::None,
    }
}

/// A step that only waits for a restart. Logging out is not always enough:
/// the systemd user manager that runs xremap can outlive the session and
/// keep the groups it started with.
pub fn after_login(title: &str, about: String) -> StepView {
    StepView {
        tone: StepTone::Attention,
        status: "Takes effect after a restart".to_owned(),
        title: title.to_owned(),
        body: plain(
            "It takes effect once you restart your computer, which you can do after setup.",
        ),
        next: Next::Continue,
        keep: None,
        details: Details::about(plain(about)),
    }
}

pub fn group_view(facts: &Facts) -> StepView {
    match facts.group {
        GroupCheck::Effective => StepView {
            tone: StepTone::Ok,
            status: "Allowed".to_owned(),
            title: "Keyboard access is allowed".to_owned(),
            body: Body::None,
            next: Next::Continue,
            keep: None,
            details: Details::about(plain(format!(
                "You're in the {INPUT_GROUP} group, and it's in effect for this session."
            ))),
        },
        GroupCheck::NeedsLogin => after_login(
            "Keyboard access is set up",
            format!(
                "You're in the {INPUT_GROUP} group, but this session started before you \
                 joined it."
            ),
        ),
        GroupCheck::NotMember => {
            let (body, next, user) = match facts.user.as_deref() {
                Some(user) => (
                    "Keyloom needs permission to see the keys you press. You'll be asked for \
                     your password.",
                    fix("Allow keyboard access", APPROVAL),
                    shell_word(user),
                ),
                None => (
                    "Keyloom needs permission to see the keys you press, but couldn't work out \
                     your user name to ask for it. Run the command under Show details, then \
                     check again.",
                    Next::Recheck,
                    "$USER".to_owned(),
                ),
            };
            StepView {
                tone: StepTone::Attention,
                status: "Not allowed yet".to_owned(),
                title: "Allow keyboard access".to_owned(),
                body: plain(body),
                next,
                keep: None,
                details: Details::about(plain(format!(
                    "Keyloom adds you to the {INPUT_GROUP} group, which may read every keyboard \
                     and mouse. Any program you run gets the same access, which is worth \
                     knowing on a shared computer. It takes effect once you restart your computer. \
                     To do it yourself, run this in a terminal:"
                )))
                .commands(format!("sudo usermod -aG {INPUT_GROUP} {user}")),
            }
        }
        GroupCheck::NoGroup => StepView {
            tone: StepTone::Blocked,
            status: "No input group".to_owned(),
            title: "Keyboard access isn't available".to_owned(),
            body: plain(
                "This system has no input group, which Keyloom relies on to allow keyboard \
                 access, so this step can't be done here.",
            ),
            next: Next::Continue,
            keep: None,
            details: Details::about(linked(
                format!("There's no {INPUT_GROUP} group in /etc/group. xremap's "),
                "guide to running without sudo",
                XREMAP_NO_SUDO_URL,
                " describes other ways to allow access.",
            )),
        },
    }
}

pub fn uinput_view(facts: &Facts) -> StepView {
    let by_hand = |situation: String| {
        Details::about(plain(format!(
            "{situation} Keyloom installs a udev rule that lets you use {UINPUT}, loads the \
             uinput module now and at every startup, and reloads udev. To do it yourself, run \
             these in a terminal:"
        )))
        .commands(uinput_commands())
    };
    let asks = || {
        plain(
            "Keyloom types your remapped keys on a virtual keyboard, which needs a one-time \
             change to the system. You'll be asked for your password.",
        )
    };
    match facts.uinput {
        UinputCheck::Writable => StepView {
            tone: StepTone::Ok,
            status: "Allowed".to_owned(),
            title: "Virtual keyboard is allowed".to_owned(),
            body: Body::None,
            next: Next::Continue,
            keep: None,
            details: Details::about(plain(format!("This session can use {UINPUT}."))),
        },
        UinputCheck::Missing { .. } => StepView {
            tone: StepTone::Attention,
            status: "Not set up".to_owned(),
            title: "Allow the virtual keyboard".to_owned(),
            body: asks(),
            next: fix("Allow virtual keyboard", APPROVAL),
            keep: None,
            details: by_hand(
                "The uinput module isn't loaded, so there's no virtual keyboard device yet."
                    .to_owned(),
            ),
        },
        UinputCheck::NotWritable {
            rule_installed: false,
        } => StepView {
            tone: StepTone::Attention,
            status: "Not allowed yet".to_owned(),
            title: "Allow the virtual keyboard".to_owned(),
            body: asks(),
            next: fix("Allow virtual keyboard", APPROVAL),
            keep: None,
            details: by_hand(format!(
                "Only the administrator can use {UINPUT} right now."
            )),
        },
        UinputCheck::NotWritable {
            rule_installed: true,
        } if facts.step_needs_login(Step::Uinput) => after_login(
            "Virtual keyboard is set up",
            format!(
                "The rule is installed ({RULES_PATH}). It lets you use {UINPUT} through the \
                 {INPUT_GROUP} group, which this session doesn't have yet."
            ),
        ),
        UinputCheck::NotWritable {
            rule_installed: true,
        } => StepView {
            tone: StepTone::Attention,
            status: "Not in effect".to_owned(),
            title: "Allow the virtual keyboard".to_owned(),
            body: plain(
                "A system rule for the virtual keyboard is installed, but this session still \
                 can't use it. Keyloom can set it up again; you'll be asked for your password.",
            ),
            next: fix("Set up again", APPROVAL),
            keep: None,
            details: by_hand(format!(
                "A rule for {UINPUT} is installed, but this session can't write to it."
            )),
        },
    }
}

pub fn service_view(facts: &Facts) -> StepView {
    let config = facts.config.as_ref().map_or_else(
        || "Keyloom's remaps".to_owned(),
        |path| path.display().to_string(),
    );
    let unit_path = service::unit_path().map_or_else(
        || service::UNIT.to_owned(),
        |path| path.display().to_string(),
    );
    let unit = service::UNIT;
    let installed = || Details::default().facts(format!("Service: {unit_path}\nRemaps: {config}"));
    let systemctl = |what: &str, args: &str| {
        Details::about(plain(format!("{what} To do it yourself, run:")))
            .commands(format!("systemctl --user {args} {unit}"))
    };
    let theirs = |path: Option<&Path>, exec_start: &str| {
        format!(
            "Your service: {}\nExecStart={}",
            path.map_or_else(|| unit.to_owned(), |path| path.display().to_string()),
            if exec_start.is_empty() {
                "(could not be read)"
            } else {
                exec_start
            }
        )
    };
    let installable = facts.xremap_path().is_some() && facts.config.is_some();

    match &facts.unit {
        UnitCheck::Keyloom {
            active: true,
            enabled: true,
        } => StepView {
            tone: StepTone::Ok,
            status: "Running".to_owned(),
            title: "Remapping is on".to_owned(),
            body: Body::None,
            next: Next::Continue,
            keep: None,
            details: installed(),
        },
        UnitCheck::Keyloom {
            active: false,
            enabled: true,
        } if !facts.has_effective_access() => {
            // Remapping starts by itself once xremap may use the
            // keyboards; say whether a login is all that takes.
            let login = [Step::InputGroup, Step::Uinput]
                .iter()
                .all(|step| facts.is_step_settled(*step));
            StepView {
                tone: StepTone::Attention,
                status: if login {
                    "Starts after a restart"
                } else {
                    "Waiting for keyboard access"
                }
                .to_owned(),
                title: "Remapping is set up".to_owned(),
                body: plain(if login {
                    "It starts on its own once you restart your computer."
                } else {
                    "It starts on its own once Keyloom may read your keyboard and use the \
                     virtual keyboard."
                }),
                next: Next::Continue,
                keep: None,
                details: installed(),
            }
        }
        UnitCheck::Foreign {
            reads_config: true,
            active: true,
            exec_start,
            path,
        } => StepView {
            tone: StepTone::Ok,
            status: "Running (your own service)".to_owned(),
            title: "Your xremap service works with Keyloom".to_owned(),
            body: plain(
                "It already uses Keyloom's remaps, so Keyloom leaves it alone and restarts it \
                 whenever your remaps change.",
            ),
            next: Next::Continue,
            keep: None,
            details: Details::default().facts(theirs(path.as_deref(), exec_start)),
        },
        UnitCheck::Foreign {
            reads_config: true,
            active: false,
            ..
        } => StepView {
            tone: StepTone::Attention,
            status: "Not running (your own service)".to_owned(),
            title: "Start your xremap service".to_owned(),
            body: plain(
                "It already uses Keyloom's remaps, but it isn't running. Keyloom leaves your \
                 service as it is and only starts it.",
            ),
            next: fix("Start service", "Starting…"),
            keep: None,
            details: systemctl(
                "Keyloom only starts your service; it never changes it.",
                "start",
            ),
        },
        UnitCheck::Unavailable => StepView {
            tone: StepTone::Blocked,
            status: "No systemd user session".to_owned(),
            title: "Remapping can't be turned on here".to_owned(),
            body: plain(
                "Keyloom runs remapping as a systemd user service, and this session doesn't \
                 have one.",
            ),
            next: Next::Continue,
            keep: None,
            details: match (facts.xremap_path(), facts.config.as_deref()) {
                (Some(binary), Some(config)) => Details::about(plain(
                    "You can run xremap on Keyloom's remaps yourself instead, for example from \
                     your desktop's autostart:",
                ))
                .commands(xremap_command(binary, config)),
                _ => Details::about(plain(
                    "Once xremap is installed, you can run it on Keyloom's remaps yourself.",
                )),
            },
        },
        // Every fix below writes Keyloom's service, which needs xremap
        // to run and a home to keep the remaps in.
        _ if !installable => {
            if facts.xremap_path().is_none() {
                StepView {
                    tone: StepTone::Attention,
                    status: "Needs xremap".to_owned(),
                    title: "Turn on remapping".to_owned(),
                    body: plain("Remapping runs through xremap, so install xremap first."),
                    next: Next::Visit(Step::Xremap, "Back to xremap"),
                    keep: None,
                    details: Details::about(plain(
                        "Keyloom's service runs xremap on your remaps, so it can only be set up \
                         once xremap is installed.",
                    )),
                }
            } else {
                StepView {
                    tone: StepTone::Blocked,
                    status: "No home folder".to_owned(),
                    title: "Remapping can't be turned on here".to_owned(),
                    body: plain("Keyloom couldn't find your home folder to keep your remaps in."),
                    next: Next::Continue,
                    keep: None,
                    details: Details::about(plain(
                        "Keyloom keeps your remaps under $XDG_CONFIG_HOME, or ~/.config when \
                         that isn't set, and neither could be found.",
                    )),
                }
            }
        }
        UnitCheck::Keyloom {
            active: true,
            enabled: false,
        } => StepView {
            tone: StepTone::Attention,
            status: "Doesn't start at login".to_owned(),
            title: "Keep remapping on".to_owned(),
            body: plain(
                "Remapping is running now, but it won't start on its own the next time you \
                 log in.",
            ),
            next: fix("Start at login", "Working…"),
            keep: None,
            details: systemctl(
                "Keyloom sets its service to start whenever you log in.",
                "enable",
            ),
        },
        UnitCheck::Keyloom {
            active: false,
            enabled: true,
        } => StepView {
            tone: StepTone::Attention,
            status: "Not running".to_owned(),
            title: "Turn remapping back on".to_owned(),
            body: plain(
                "Remapping is set up but stopped: it was paused from the header, or it failed \
                 to start.",
            ),
            next: fix("Start remapping", "Starting…"),
            keep: None,
            details: systemctl(
                &format!(
                    "Keyloom starts its service, which runs xremap on your remaps. If it fails \
                     again, journalctl --user -u {unit} shows why."
                ),
                "start",
            ),
        },
        UnitCheck::Keyloom {
            active: false,
            enabled: false,
        } => StepView {
            tone: StepTone::Attention,
            status: "Turned off".to_owned(),
            title: "Turn on remapping".to_owned(),
            body: plain("Remapping is set up but turned off, and it won't start when you log in."),
            next: fix("Turn on remapping", "Turning on…"),
            keep: None,
            // Like the fix, the command only starts xremap now where it
            // may already use the keyboards; otherwise it would fail
            // until the next login.
            details: if facts.has_effective_access() {
                systemctl(
                    "Keyloom starts its service now and whenever you log in.",
                    "enable --now",
                )
            } else {
                systemctl(
                    "Keyloom sets its service to start whenever you log in; remapping begins \
                     once keyboard access is in effect.",
                    "enable",
                )
            },
        },
        UnitCheck::Stale { .. } => StepView {
            tone: StepTone::Attention,
            status: "Needs an update".to_owned(),
            title: "Update remapping".to_owned(),
            body: plain(
                "Remapping was set up for a different xremap or desktop than this one. \
                 Updating fixes that and restarts remapping; no password is needed.",
            ),
            next: fix("Update remapping", "Updating…"),
            keep: None,
            details: Details::about(plain(format!(
                "Keyloom rewrites its service at {unit_path} for the xremap and desktop you have \
                 now, and restarts it. The service runs xremap on {config}."
            ))),
        },
        UnitCheck::Foreign {
            reads_config: false,
            exec_start,
            path,
            ..
        } => StepView {
            tone: StepTone::Attention,
            status: "Doesn't use Keyloom's remaps".to_owned(),
            title: "Replace your xremap service?".to_owned(),
            body: plain(
                "You already have an xremap service, but it doesn't use Keyloom's remaps, so \
                 changes made here won't apply. Keyloom can replace it and keep yours as a \
                 backup.",
            ),
            next: fix("Replace service", "Replacing…"),
            keep: Some("Keep mine"),
            details: Details::about(plain(format!(
                "Keeping yours leaves Keyloom's remaps unused. To keep it and use them too, add \
                 {config} to its xremap command after its own configuration file, restart it, \
                 and check again."
            )))
            .facts(theirs(path.as_deref(), exec_start)),
        },
        UnitCheck::Missing => StepView {
            tone: StepTone::Attention,
            status: "Not set up".to_owned(),
            title: "Turn on remapping".to_owned(),
            body: plain(
                "Keyloom runs xremap in the background whenever you're logged in, so your \
                 remaps work in every application. No password is needed.",
            ),
            next: fix("Turn on remapping", "Turning on…"),
            keep: None,
            details: Details {
                saves_service: true,
                ..Details::about(plain(format!(
                    "Keyloom keeps its service at {unit_path}. It runs xremap on {config}, \
                     starts whenever you log in, and restarts whenever your remaps change. To \
                     turn it on yourself, save the file first; setup then shows the command \
                     that starts it."
                )))
            },
        },
    }
}

/// The command line the service runs, for a shell.
pub fn xremap_command(binary: &Path, config: &Path) -> String {
    let mut command = shell_word(&binary.to_string_lossy());
    command.push_str(" --watch ");
    command.push_str(&shell_word(&config.to_string_lossy()));
    command
}

/// A page's place among setup's pages.
pub fn page_index(page: SetupPage) -> usize {
    match page {
        SetupPage::Welcome => 0,
        SetupPage::Step(step) => 1 + step.index(),
        SetupPage::Finish => 1 + Step::ALL.len(),
    }
}

/// The one accented button on a step page: what it says, and what
/// pressing it sends (`None` while it can't be pressed).
pub fn main_action(setup: &Setup, step: Step, next: Next) -> (&'static str, Option<Message>) {
    match next {
        Next::Wait => ("Checking…", None),
        Next::Fix { working, .. } if setup.is_working(step) => (working, None),
        // One fix at a time.
        Next::Fix { label, .. } => (
            label,
            (!setup.is_acting()).then_some(Message::SetupAct(step)),
        ),
        Next::Recheck if setup.probing => ("Checking…", None),
        Next::Recheck => (
            "Check again",
            (!setup.is_acting()).then_some(Message::SetupRecheck),
        ),
        Next::Visit(target, label) => (label, Some(Message::SetupPage(SetupPage::Step(target)))),
        Next::Continue => ("Continue", Some(Message::SetupContinue)),
    }
}

/// What a step page works from: what the step's page says, the page's
/// button as it stands (a fix that failed for want of a way to ask for
/// the administrator's password can only be looked at again), and the
/// failure to show, if the step's fix failed.
pub fn step_status(setup: &Setup, step: Step) -> (StepView, Next, Option<&ActionError>) {
    let view = setup
        .facts
        .as_ref()
        .map_or_else(|| checking(step), |facts| step_view(facts, step));
    let error = setup
        .error
        .as_ref()
        .filter(|(failed, _)| *failed == step)
        .map(|(_, error)| error);
    // Without pkexec, asking again cannot work: the way on is by hand.
    let next = match (view.next, error) {
        (Next::Fix { .. }, Some(ActionError::NoPolkit)) => Next::Recheck,
        (next, _) => next,
    };
    (view, next, error)
}

/// One of the buttons under a step's details.
#[derive(Clone, Debug)]
pub struct DetailAction {
    pub label: &'static str,
    /// What pressing it sends; `None` while it can't be pressed.
    pub message: Option<Message>,
    /// Set apart from the others: the way past the step.
    pub apart: bool,
}

/// The buttons under a step's details: saving the service file, copying
/// the commands, looking again, and a way past the step for those who
/// would rather not have Keyloom do it.
pub fn detail_actions(
    setup: &Setup,
    step: Step,
    next: Next,
    details: &Details,
    can_skip: bool,
) -> Vec<DetailAction> {
    let idle = !setup.probing && !setup.is_acting();
    let mut actions = Vec::with_capacity(4);
    if details.saves_service {
        actions.push(DetailAction {
            label: if setup.saving {
                "Saving…"
            } else {
                "Save service file"
            },
            message: idle.then_some(Message::SetupSaveService),
            apart: false,
        });
    }
    if let Some(text) = details.text.clone().filter(|_| details.copyable) {
        actions.push(DetailAction {
            label: if setup.copied { "Copied" } else { "Copy" },
            message: Some(Message::SetupCopy(text)),
            apart: false,
        });
    }
    // The main button already looks again where that is the way on.
    if next != Next::Recheck {
        actions.push(DetailAction {
            label: if setup.probing {
                "Checking…"
            } else {
                "Check again"
            },
            message: idle.then_some(Message::SetupRecheck),
            apart: false,
        });
    }
    if can_skip && matches!(next, Next::Fix { .. } | Next::Recheck | Next::Visit(..)) {
        actions.push(DetailAction {
            label: "Skip this step",
            message: (!setup.is_working(step)).then_some(Message::SetupContinue),
            apart: true,
        });
    }
    actions
}

/// Whether a step shows as done in the progress dots: one setup passes
/// over, having nothing to ask.
pub fn page_done(index: usize, facts: Option<&Facts>) -> bool {
    index
        .checked_sub(1)
        .and_then(|step| Step::ALL.get(step))
        .zip(facts)
        .is_some_and(|(step, facts)| !facts.wants_attention(*step))
}

/// The summary page's heading and opening words.
pub fn finish_words(facts: Option<&Facts>) -> (&'static str, &'static str) {
    let resume = facts.and_then(resume_step);
    match facts {
        None => (
            "Checking your system…",
            "Keyloom is looking at how this system is set up.",
        ),
        Some(facts) if facts.is_all_ok() => (
            "You're all set",
            "Click any key on the keyboard to choose what it does. Your changes save and apply \
             on their own.",
        ),
        Some(facts) if facts.is_configured() => (
            "Almost there",
            "Restart your computer to finish. Remapping starts on its own after that, and \
             anything you set up now is kept.",
        ),
        Some(_) if resume.is_some() => (
            "Setup isn't finished",
            "Some steps still need you. Continue now, or come back any time from the ⋯ menu. \
             Anything you've set up is kept.",
        ),
        Some(_) => (
            "Setup isn't finished",
            "Some steps can't be done on this system; select one to see why. Anything you've \
             set up is kept.",
        ),
    }
}

/// Where an unfinished setup picks up again: the first step the user
/// can still do something about.
pub fn resume_step(facts: &Facts) -> Option<Step> {
    if facts.is_configured() {
        return None;
    }
    Step::ALL.into_iter().find(|step| {
        facts.wants_attention(*step)
            && matches!(
                step_view(facts, *step).next,
                Next::Fix { .. } | Next::Recheck | Next::Visit(..)
            )
    })
}

/// What the removal does, as commands to paste into a terminal: the
/// way to do it by hand, and a plain account of what Keyloom runs.
pub fn removal_commands(plan: &Plan, leave_group: bool) -> String {
    let mut lines: Vec<String> = Vec::with_capacity(9);
    if let Some(unit) = &plan.unit {
        lines.push(format!("systemctl --user disable --now {}", service::UNIT));
        lines.push(format!("rm {}", shell_word(&unit.to_string_lossy())));
        lines.push("systemctl --user daemon-reload".to_owned());
    }
    if let Some(xremap) = &plan.xremap {
        lines.push(format!("rm {}", shell_word(&xremap.to_string_lossy())));
    }
    if plan.rule {
        lines.push(format!("sudo rm {RULES_PATH}"));
    }
    if plan.module {
        lines.push(format!("sudo rm {}", removal::MODULES_PATH));
    }
    if plan.rule || plan.module {
        lines.push("sudo udevadm control --reload-rules".to_owned());
        lines.push("sudo udevadm trigger --subsystem-match=misc --sysname-match=uinput".to_owned());
    }
    if leave_group && let Some(user) = &plan.group_member {
        lines.push(format!(
            "sudo gpasswd -d {} {INPUT_GROUP}",
            shell_word(user)
        ));
    }
    lines.join("\n")
}

/// The dialog's heading and opening words for what was found.
pub fn removal_intro(removal: &Removal) -> (&'static str, &'static str) {
    match &removal.plan {
        None => (
            "Remove remapping setup?",
            "Checking what Keyloom installed…",
        ),
        Some(plan) if plan.has_installed() => (
            "Remove remapping setup?",
            "Keyloom removes what it installed to make remapping work, and remapping stops. \
             Your profiles and mappings are kept.",
        ),
        Some(_) => (
            "Nothing to remove",
            "Keyloom found nothing of its own on this system. An xremap, a service, or a \
             rule that came from somewhere else is left alone.",
        ),
    }
}

/// What the removal will take out: each thing, in the words setup used
/// for it, and what removing it means.
pub fn removal_items(plan: &Plan) -> Vec<(&'static str, &'static str)> {
    let mut items = Vec::with_capacity(3);
    if plan.unit.is_some() {
        items.push((
            "Remapping service",
            "Stopped, no longer started when you log in, and its file deleted.",
        ));
    }
    if plan.xremap.is_some() {
        items.push(("xremap", "The copy Keyloom downloaded is deleted."));
    }
    if plan.rule || plan.module {
        items.push((
            "Virtual keyboard",
            "The access rule and the setting that loads it at startup are deleted.",
        ));
    }
    items
}

/// Whether the removal dialog has anything to offer: something of
/// Keyloom's to remove, or the choice about the group. Without either
/// the only way on is out.
pub fn removal_offers(removal: &Removal) -> bool {
    removal
        .plan
        .as_ref()
        .is_none_or(|plan| plan.has_installed() || plan.group_member.is_some())
}

/// What the button that goes ahead with the removal says.
pub fn removal_label(removal: &Removal) -> &'static str {
    match &removal.plan {
        Some(plan) if removal.busy && plan.needs_admin(removal.leave_group) => APPROVAL,
        _ if removal.busy => "Removing…",
        Some(plan) if !plan.has_installed() => "Leave the group",
        _ => "Remove setup",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Facts for every combination of the states the step pages tell
    /// apart.
    fn every_system() -> Vec<Facts> {
        use crate::session::Session;
        use std::path::PathBuf;

        let cosmic = Session {
            desktop: Some(Desktop::Cosmic),
            x11: false,
        };
        let found =
            |desktops: Option<Vec<Desktop>>, managed: bool, version: &str| XremapCheck::Found {
                path: if managed {
                    install::managed_path().unwrap_or_else(|| PathBuf::from("/xremap"))
                } else {
                    PathBuf::from("/usr/bin/xremap")
                },
                version: Some(version.to_owned()),
                desktops,
                managed,
            };
        let xremaps = [
            XremapCheck::Missing,
            found(Some(vec![Desktop::Cosmic]), false, "0.15.13"),
            found(Some(vec![Desktop::Gnome]), false, "0.15.13"),
            found(None, false, "0.15.12"),
            found(Some(Desktop::ALL.to_vec()), true, install::RELEASE),
            found(Some(Desktop::ALL.to_vec()), true, "0.15.12"),
        ];
        let groups = [
            GroupCheck::Effective,
            GroupCheck::NeedsLogin,
            GroupCheck::NotMember,
            GroupCheck::NoGroup,
        ];
        let uinputs = [
            UinputCheck::Writable,
            UinputCheck::Missing {
                rule_installed: false,
            },
            UinputCheck::NotWritable {
                rule_installed: false,
            },
            UinputCheck::NotWritable {
                rule_installed: true,
            },
        ];
        let foreign = |reads_config, active| UnitCheck::Foreign {
            exec_start: "/usr/bin/xremap /home/me/mine.yml".to_owned(),
            reads_config,
            active,
            path: Some(PathBuf::from(
                "/home/me/.config/systemd/user/xremap.service",
            )),
        };
        let units = [
            UnitCheck::Keyloom {
                active: true,
                enabled: true,
            },
            UnitCheck::Keyloom {
                active: true,
                enabled: false,
            },
            UnitCheck::Keyloom {
                active: false,
                enabled: true,
            },
            UnitCheck::Keyloom {
                active: false,
                enabled: false,
            },
            UnitCheck::Stale { active: true },
            foreign(true, true),
            foreign(true, false),
            foreign(false, true),
            UnitCheck::Missing,
            UnitCheck::Unavailable,
        ];

        let mut systems = Vec::new();
        for xremap in &xremaps {
            for group in groups {
                for uinput in uinputs {
                    for unit in &units {
                        for user in [Some("me"), None] {
                            for config in [Some("/home/me/.config/xremap/keyloom.yml"), None] {
                                systems.push(Facts {
                                    user: user.map(str::to_owned),
                                    xremap: xremap.clone(),
                                    group,
                                    uinput,
                                    unit: unit.clone(),
                                    config: config.map(PathBuf::from),
                                    session: cosmic,
                                });
                            }
                        }
                    }
                }
            }
        }
        systems
    }

    #[test]
    fn a_page_offers_exactly_the_fix_setup_would_run() {
        for facts in every_system() {
            for step in Step::ALL {
                let view = step_view(&facts, step);
                assert_eq!(
                    matches!(view.next, Next::Fix { .. }),
                    facts.can_fix(step),
                    "{step:?} on {facts:?}"
                );
                // A page setup passes over must agree there is nothing
                // left to do on it.
                if !facts.wants_attention(step) {
                    assert_eq!(view.next, Next::Continue, "{step:?} on {facts:?}");
                    assert!(view.keep.is_none());
                }
                // The only choice beside the fix is keeping a service.
                if view.keep.is_some() {
                    assert!(matches!(view.next, Next::Fix { .. }));
                }
                assert!(!view.title.is_empty() && !view.status.is_empty());
            }
        }
    }

    #[test]
    fn a_page_that_needs_the_user_to_act_by_hand_says_how() {
        for facts in every_system() {
            for step in Step::ALL {
                let view = step_view(&facts, step);
                match view.next {
                    // Anything left to do comes with details, which say
                    // how to do it by hand and hold the way past it.
                    Next::Fix { .. } | Next::Recheck => {
                        assert!(!view.details.is_empty(), "{step:?} on {facts:?}");
                    }
                    Next::Visit(target, _) => {
                        assert_ne!(target, step);
                        assert!(!view.details.is_empty(), "{step:?} on {facts:?}");
                    }
                    Next::Wait | Next::Continue => {}
                }
                // Commands to copy are only ever offered as commands.
                if view.details.copyable {
                    assert!(view.details.text.is_some());
                }
            }
        }
    }

    #[test]
    fn an_unfinished_summary_picks_up_where_the_user_can_act() {
        for facts in every_system() {
            match resume_step(&facts) {
                Some(step) => {
                    assert!(!facts.is_configured());
                    assert!(facts.wants_attention(step));
                    // Nothing earlier was left for the user to do.
                    for earlier in &Step::ALL[..step.index()] {
                        assert!(
                            !facts.wants_attention(*earlier)
                                || step_view(&facts, *earlier).next == Next::Continue,
                            "{earlier:?} on {facts:?}"
                        );
                    }
                }
                // A finished summary, or one whose open steps are all
                // beyond the user's reach, only closes.
                None => assert!(
                    facts.is_configured()
                        || Step::ALL.iter().all(|step| {
                            !facts.wants_attention(*step)
                                || step_view(&facts, *step).next == Next::Continue
                        }),
                    "{facts:?}"
                ),
            }
        }
    }

    #[test]
    fn turning_the_service_on_by_hand_saves_the_file_before_any_command() {
        let unit_path = service::unit_path().map_or_else(
            || service::UNIT.to_owned(),
            |path| path.display().to_string(),
        );
        let systems = every_system();
        for facts in &systems {
            let details = step_view(facts, Step::Service).details;
            // Saving is offered exactly where the file is missing and
            // could be written, and never beside commands that would
            // need it in place.
            assert_eq!(details.saves_service, facts.can_save_service(), "{facts:?}");
            if details.saves_service {
                assert!(details.text.is_none(), "{facts:?}");
                let Body::Plain(about) = &details.about else {
                    panic!("the service step explains itself in plain text");
                };
                assert!(about.contains(&unit_path), "{about}");
                let config = facts.config.as_ref().expect("a configuration to run");
                assert!(about.contains(&*config.to_string_lossy()), "{about}");
            }
            // Any systemctl command shown acts on a unit that exists.
            if let Some(text) = &details.text
                && text.contains("systemctl")
            {
                assert!(
                    !matches!(facts.unit, UnitCheck::Missing | UnitCheck::Unavailable),
                    "{facts:?}"
                );
            }
        }

        // Once saved, the page shows the command that turns it on, which
        // starts xremap right away only where it may use the keyboards.
        let saved = UnitCheck::Keyloom {
            active: false,
            enabled: false,
        };
        for (access, command) in [
            (true, "systemctl --user enable --now xremap.service"),
            (false, "systemctl --user enable xremap.service"),
        ] {
            let facts = systems
                .iter()
                .find(|facts| {
                    facts.unit == saved
                        && facts.has_effective_access() == access
                        && facts.can_fix(Step::Service)
                })
                .expect("a system with the file saved");
            let details = step_view(facts, Step::Service).details;
            assert!(details.copyable);
            assert_eq!(details.text.as_deref(), Some(command));
            assert!(!details.saves_service);
        }
    }

    #[test]
    fn manual_commands_quote_what_a_shell_would_split() {
        assert_eq!(shell_word("/usr/bin/xremap"), "/usr/bin/xremap");
        assert_eq!(shell_word("$USER"), "$USER");
        assert_eq!(
            shell_word("/home/Jo Doe/.config/xremap/keyloom.yml"),
            "'/home/Jo Doe/.config/xremap/keyloom.yml'"
        );
        assert_eq!(shell_word("it's"), r"'it'\''s'");
        assert_eq!(shell_word(""), "''");
        assert_eq!(
            xremap_command(
                Path::new("/usr/bin/xremap"),
                Path::new("/home/Jo Doe/keyloom.yml"),
            ),
            "/usr/bin/xremap --watch '/home/Jo Doe/keyloom.yml'"
        );
    }
}
