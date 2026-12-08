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
