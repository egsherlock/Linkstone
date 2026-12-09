//! Classifying what is at P into exactly one kind, K0 to K9 (FAILURE-MODES section 2),
//! and the I-2 component walk. Classification reads fresh from disk every time; call it
//! immediately before each account's step (I-3).

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::platform::{
    FileIdentity, Fs, Identity, LinkInfo, LinkOps, Node, PlatformErrorKind, is_broken_link_code,
};
use crate::walk::{self, Totals};

/// The ten kinds of FAILURE-MODES section 2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    /// K0: nothing there.
    Absent,
    /// K1: a real folder with at least one file (or link) at any depth.
    RealWithContent,
    /// K2: a real folder with no files at any depth.
    RealEmpty,
    /// K3: a link resolving to the main's folder M.
    SharedWithMain,
    /// K4: a link whose target is another account's settings folder in this version
    /// (including a chain through that account to M, EX-11).
    SharedWithAccount,
    /// K5: a link to a folder that is no account's settings folder in this version.
    SharedOutside,
    /// K6: a link that cannot be followed (gone, loop, relative junction, to a file).
    Broken,
    /// K7: not a folder: a plain file, or on Windows a file symbolic link. On Unix every
    /// symlink at P is a link, and one that does not lead to a folder is K6.
    File,
    /// K8: any other reparse point, or a junction to a volume root. Never touched.
    OtherReparse,
    /// K9: the read itself was refused.
    Unreadable,
}

impl Kind {
    /// "K0" to "K9", for logs and reports.
    pub fn label(self) -> &'static str {
        match self {
            Kind::Absent => "K0",
            Kind::RealWithContent => "K1",
            Kind::RealEmpty => "K2",
            Kind::SharedWithMain => "K3",
            Kind::SharedWithAccount => "K4",
            Kind::SharedOutside => "K5",
            Kind::Broken => "K6",
            Kind::File => "K7",
            Kind::OtherReparse => "K8",
            Kind::Unreadable => "K9",
        }
    }
}

/// Another account's settings folder in the same version, for K4.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OtherSettings {
    /// The caller's own index for this account; returned in [`Classification::other`].
    pub key: usize,
    /// Identity of that P itself, not followed (a link object if it is a link).
    pub no_follow: FileIdentity,
    /// Identity that P resolves to, if it resolves.
    pub followed: Option<FileIdentity>,
}

/// What P is compared against.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Context {
    /// Identity of M, the main's real settings folder. `None` before a main is chosen:
    /// then nothing classifies as K3.
    pub main: Option<FileIdentity>,
    /// Every other account's P in this version (not the main's, not P's own).
    pub others: Vec<OtherSettings>,
}

impl Context {
    /// Build a context from paths: `main` is M, `others` are other accounts' P paths
    /// keyed by their index in the slice. Paths that are absent are skipped.
    pub fn from_paths(
        identity: &dyn Identity,
        main: Option<&Path>,
        others: &[&Path],
    ) -> Result<Self, CoreError> {
        let main = match main {
            Some(m) => match identity.identity(m) {
                Ok(id) => Some(id),
                Err(e) if e.is_not_found() => None,
                Err(e) => return Err(e.into()),
            },
            None => None,
        };
        let mut list = Vec::new();
        for (key, p) in others.iter().enumerate() {
            let no_follow = match identity.identity_no_follow(p) {
                Ok(id) => id,
                Err(e) if e.is_not_found() => continue,
                Err(e) => return Err(e.into()),
            };
            list.push(OtherSettings {
                key,
                no_follow,
                followed: identity.identity(p).ok(),
            });
        }
        Ok(Self { main, others: list })
    }
}

/// The result for one P.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Classification {
    pub kind: Kind,
    /// The raw facts read from disk.
    pub node: Node,
    /// For K4: the matching [`OtherSettings::key`].
    pub other: Option<usize>,
    /// For K4: the link's first hop is itself a link that ends at M (EX-11 chain).
    pub chain_to_main: bool,
    /// For K6 and K9: the OS error code.
    pub code: Option<i32>,
    /// For K1 and K2: what is inside (links inside count as files and are never
    /// followed).
    pub contents: Option<Totals>,
}

impl Classification {
    fn simple(kind: Kind, node: Node) -> Self {
        Self {
            kind,
            node,
            other: None,
            chain_to_main: false,
            code: None,
            contents: None,
        }
    }

    /// The link's facts, for K3 to K6.
    pub fn link(&self) -> Option<&LinkInfo> {
        match &self.node {
            Node::DirLink(l) | Node::FileLink(l) => Some(l),
            _ => None,
        }
    }
}

/// Classify what is at `p` (I-3). Never changes anything.
pub fn classify(
    links: &dyn LinkOps,
    fs: &dyn Fs,
    p: &Path,
    ctx: &Context,
) -> Result<Classification, CoreError> {
    let node = links.inspect(p)?;
    Ok(match &node {
        Node::Absent => Classification::simple(Kind::Absent, node),
        Node::Unreadable { code } => {
            let code = *code;
            let mut c = Classification::simple(Kind::Unreadable, node);
            c.code = Some(code);
            c
        }
        Node::File { .. } | Node::FileLink(_) => Classification::simple(Kind::File, node),
        Node::OtherReparse { .. } => Classification::simple(Kind::OtherReparse, node),
        Node::Directory { .. } => match walk::walk(fs, p) {
            Ok(entries) => {
                let totals = walk::totals(&entries);
                let real_files = entries
                    .iter()
                    .filter(|e| e.kind != crate::platform::EntryKind::Directory)
                    .filter(|e| {
                        !e.rel
                            .file_name()
                            .is_some_and(crate::platform::is_system_litter)
                    })
                    .count();
                let kind = if real_files == 0 {
                    Kind::RealEmpty
                } else {
                    Kind::RealWithContent
                };
                let mut c = Classification::simple(kind, node);
                c.contents = Some(totals);
                c
            }
            Err(e)
                if e.path.as_deref() == Some(p)
                    && matches!(
                        e.kind,
                        PlatformErrorKind::AccessDenied | PlatformErrorKind::SharingViolation
                    ) =>
            {
                let mut c = Classification::simple(Kind::Unreadable, node);
                c.code = e.code;
                c
            }
            // Something deeper could not be read: there is content we cannot see, so it
            // is never "empty".
            Err(_) => Classification::simple(Kind::RealWithContent, node),
        },
        Node::DirLink(info) => classify_link(links, info.clone(), ctx),
    })
}

fn classify_link(links: &dyn LinkOps, info: LinkInfo, ctx: &Context) -> Classification {
    if info.volume_root_target {
        return Classification::simple(Kind::OtherReparse, Node::DirLink(info));
    }
    let resolved = match info.resolves_to {
        Ok(id) => id,
        Err(code) => {
            let kind = if is_broken_link_code(code) {
                Kind::Broken
            } else {
                Kind::Unreadable
            };
            let mut c = Classification::simple(kind, Node::DirLink(info));
            c.code = Some(code);
            return c;
        }
    };
    if info.target_is_dir == Some(false) {
        // Followed to a file. Windows reports this as 267 on the open (E18); on Unix the
        // open succeeds, so it is decided here. Either way it is broken as a folder.
        let mut c = Classification::simple(Kind::Broken, Node::DirLink(info));
        c.code = None;
        return c;
    }
    // The first hop: is the stored target another account's P itself (K4), possibly a
    // link on to M (chain, EX-11)?
    let first_hop = info
        .target_path
        .as_deref()
        .and_then(|t| links.inspect(t).ok());
    let (hop_identity, hop_is_link) = match &first_hop {
        Some(Node::DirLink(l)) => (Some(l.identity), true),
        Some(Node::Directory { identity, .. }) => (Some(*identity), false),
        _ => (None, false),
    };
    if let Some(hop) = hop_identity
        && let Some(o) = ctx.others.iter().find(|o| o.no_follow == hop)
    {
        let mut c = Classification::simple(Kind::SharedWithAccount, Node::DirLink(info));
        c.other = Some(o.key);
        c.chain_to_main = hop_is_link && ctx.main == Some(resolved);
        return c;
    }
    if ctx.main == Some(resolved) {
        return Classification::simple(Kind::SharedWithMain, Node::DirLink(info));
    }
    if let Some(o) = ctx
        .others
        .iter()
        .find(|o| o.no_follow == resolved || o.followed == Some(resolved))
    {
        let mut c = Classification::simple(Kind::SharedWithAccount, Node::DirLink(info));
        c.other = Some(o.key);
        return c;
    }
    Classification::simple(Kind::SharedOutside, Node::DirLink(info))
}

/// I-2: `from` (the version folder) and every folder below it down to and including
/// `account_dir` must be a plain folder. A link anywhere means "moved by another tool"
/// (EX-09 for the account folder, EX-10 for `WTF`, `Account` or the version folder).
pub fn require_real_path(
    identity: &dyn Identity,
    account_dir: &Path,
    from: &Path,
) -> Result<(), CoreError> {
    identity
        .require_real_components(account_dir, from)
        .map_err(CoreError::from)
}
