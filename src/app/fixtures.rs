//! Systems for tests to stage: what the setup checks would find on a
//! machine in order, on one with nothing, and in between. They are
//! literals, never read from the machine the tests run on, and both
//! interfaces' tests use them.

use std::path::PathBuf;

use crate::install;
use crate::removal;
use crate::session::{Desktop, Session};
use crate::setup::{Facts, GroupCheck, UinputCheck, UnitCheck, XremapCheck};

pub const CONFIG: &str = "/home/blake/.config/xremap/keyloom.yml";
pub const UNIT_PATH: &str = "/home/blake/.config/systemd/user/xremap.service";

/// A system where everything is in order: the user's own xremap on a
/// COSMIC Wayland session, access granted, Keyloom's unit running.
pub fn ready() -> Facts {
    Facts {
        user: Some("blake".to_owned()),
        xremap: found(false, Some(install::RELEASE), Some(vec![Desktop::Cosmic])),
        group: GroupCheck::Effective,
        uinput: UinputCheck::Writable,
        unit: UnitCheck::Keyloom {
            active: true,
            enabled: true,
        },
        config: Some(PathBuf::from(CONFIG)),
        session: Session {
            desktop: Some(Desktop::Cosmic),
            x11: false,
        },
    }
}

/// [`ready`] with some facts changed.
pub fn facts(edit: impl FnOnce(&mut Facts)) -> Facts {
    let mut facts = ready();
    edit(&mut facts);
    facts
}

/// An xremap that was found: the user's own or Keyloom's download, at
/// some version, listing the desktops it can ask (or not).
pub fn found(managed: bool, version: Option<&str>, desktops: Option<Vec<Desktop>>) -> XremapCheck {
    XremapCheck::Found {
        path: PathBuf::from(if managed {
            "/home/blake/.local/bin/xremap"
        } else {
            "/usr/bin/xremap"
        }),
        version: version.map(str::to_owned),
        desktops,
        managed,
    }
}

/// A unit somebody else wrote, running or not, loading Keyloom's
/// config or their own.
pub fn foreign(reads_config: bool, active: bool) -> UnitCheck {
    let config = if reads_config {
        CONFIG
    } else {
        "/home/blake/.config/xremap/config.yml"
    };
    UnitCheck::Foreign {
        exec_start: format!("/usr/bin/xremap --watch {config}"),
        reads_config,
        active,
        path: Some(PathBuf::from(UNIT_PATH)),
    }
}

/// Everything setup has to do on a system with nothing: xremap missing,
/// no access, no service.
pub fn fresh_system() -> Facts {
    facts(|f| {
        f.xremap = XremapCheck::Missing;
        f.group = GroupCheck::NotMember;
        f.uinput = UinputCheck::Missing {
            rule_installed: false,
        };
        f.unit = UnitCheck::Missing;
    })
}

/// Systems that more than one test starts from, each [`ready`] but for
/// one thing.
pub mod systems {
    use super::*;

    pub fn xremap_missing() -> Facts {
        facts(|f| f.xremap = XremapCheck::Missing)
    }

    pub fn xremap_outdated() -> Facts {
        facts(|f| f.xremap = found(true, Some("0.15.10"), Some(vec![Desktop::Cosmic])))
    }

    pub fn not_member() -> Facts {
        facts(|f| f.group = GroupCheck::NotMember)
    }

    pub fn uinput_missing() -> Facts {
        facts(|f| {
            f.uinput = UinputCheck::Missing {
                rule_installed: false,
            }
        })
    }

    pub fn service_missing() -> Facts {
        facts(|f| f.unit = UnitCheck::Missing)
    }

    pub fn service_stale() -> Facts {
        facts(|f| f.unit = UnitCheck::Stale { active: true })
    }

    pub fn service_foreign_kept() -> Facts {
        facts(|f| f.unit = foreign(false, true))
    }

    pub fn service_foreign_stopped() -> Facts {
        facts(|f| f.unit = foreign(true, false))
    }

    /// Everything done except the login that makes access effective.
    pub fn waiting_for_login() -> Facts {
        facts(|f| {
            f.group = GroupCheck::NeedsLogin;
            f.uinput = UinputCheck::NotWritable {
                rule_installed: true,
            };
            f.unit = UnitCheck::Keyloom {
                active: false,
                enabled: true,
            };
        })
    }

    /// A home folder with a space in its name, and a unit of the user's
    /// own with a long command line: what the details have to wrap.
    pub fn long_paths() -> Facts {
        facts(|f| {
            f.config = Some(PathBuf::from("/home/Jo Doe/.config/xremap/keyloom.yml"));
            f.unit = UnitCheck::Foreign {
                exec_start: "/opt/xremap/bin/xremap --watch=config --device 'Keychron K2' \
                             --device 'ZSA Moonlander Mark I' --mouse \
                             /home/Jo Doe/.config/xremap/base.yml \
                             /home/Jo Doe/.config/xremap/work.yml"
                    .to_owned(),
                reads_config: false,
                active: true,
                path: Some(PathBuf::from(
                    "/home/Jo Doe/.config/systemd/user/xremap.service",
                )),
            };
        })
    }
}

/// A system where setup installed everything itself, for a user it
/// also added to the `input` group.
pub fn everything_installed() -> removal::Plan {
    removal::Plan {
        unit: Some(PathBuf::from(UNIT_PATH)),
        xremap: Some(PathBuf::from("/home/blake/.local/bin/xremap")),
        rule: true,
        module: true,
        group_member: Some("blake".to_owned()),
    }
}
