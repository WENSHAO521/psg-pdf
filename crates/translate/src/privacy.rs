//! What leaves this computer, and the consent it needs.

/// How much of a document a request carries, from least to most.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DataScope {
    /// Text the person selected.
    Selection,
    /// The text of chosen pages.
    Pages,
    /// The text of the whole document.
    FullText,
    /// Page images (scans sent for recognition and translation).
    Images,
}

impl std::fmt::Display for DataScope {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Selection => "the selected text",
            Self::Pages => "the text of the chosen pages",
            Self::FullText => "the text of the whole document",
            Self::Images => "page images",
        })
    }
}

/// Where a provider does its work.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Location {
    /// On this computer: nothing is sent anywhere.
    OnDevice,
    /// A service reached over the network, named by its host (shown to the person).
    Remote { host: String },
}

/// What the person has agreed may be sent to a remote provider. The default agrees to nothing,
/// so a remote provider can't be used until the person says so; on-device providers need none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Consent {
    /// The most the person agreed to send; `None` sends nothing.
    pub up_to: Option<DataScope>,
}

impl Consent {
    /// Consent to send up to `scope`.
    pub fn up_to(scope: DataScope) -> Self {
        Self { up_to: Some(scope) }
    }

    /// Whether a request carrying `scope` to a provider at `location` may go.
    pub fn allows(&self, location: &Location, scope: DataScope) -> bool {
        match location {
            Location::OnDevice => true,
            Location::Remote { .. } => self.up_to.is_some_and(|agreed| scope <= agreed),
        }
    }
}
