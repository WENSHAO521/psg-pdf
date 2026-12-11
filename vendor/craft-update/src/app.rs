//! Which app an installer or an update works on.

/// A Craft App, as its releases and installers know it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct App {
    /// Machine name: repo, binary, package and asset stem (`photocraft`).
    pub id: &'static str,
    /// Display name (`PhotoCraft`).
    pub name: &'static str,
    /// What it's for, in a few words (English). Written into the menu entries installers add.
    pub tagline: &'static str,
    /// GitHub `owner/repo`. Releases are only ever downloaded from this repository.
    pub repo: &'static str,
    /// Older names its release assets may carry (PdfCraft shipped as PrintCraft until 0.2.1).
    pub former_ids: &'static [&'static str],
    /// Older display names its installers registered (PdfCraft's MSI said PrintCraft until 0.2.1).
    pub former_names: &'static [&'static str],
    /// Its 128 px PNG icon, for the menu entry written beside an AppImage. `None`: no icon.
    pub icon_png: Option<&'static [u8]>,
    /// Its accent colour (sRGB), for the update prompt's buttons and highlights: the app's brand
    /// colour, as ArtCraft Launcher shows it. `None`: the default blue.
    pub accent: Option<[u8; 3]>,
    /// Who makes it, shown as "by <developer>" in the update prompt. [`DEVELOPER`] unless the app
    /// says otherwise.
    pub developer: &'static str,
    /// PSG patch: the reverse-DNS id its packages carry (macOS bundle id, Flatpak id, Linux
    /// desktop-file id). `None`: `ai.storyteller.<id>`.
    pub app_id: Option<&'static str>,
    /// PSG patch: the Ed25519 public key (64 hex digits) that signs its releases'
    /// `SHA256SUMS.txt` ([`crate::signature`]). With a key, an update installs only files the
    /// signed list vouches for, and no longer needs an Authenticode or Developer ID signature.
    /// `None` or blank: the upstream checks.
    pub update_key: Option<&'static str>,
    /// PSG patch: the `Publisher` its Windows Installer packages register (the MSI's
    /// `Manufacturer`). An uninstall record from anyone else is never taken for this app's, so
    /// this must match the package or an MSI copy finds no record of itself and can't update.
    /// [`PUBLISHER`] unless the app says otherwise.
    pub publisher: &'static str,
    /// PSG patch: the name its install footprint uses, when the app was renamed but its installs
    /// were not: the Windows install folder and `SOFTWARE\<name>` key, the macOS `<name>.app`
    /// bundle, the updater's own per-user folders and the portable `<Name>Data` folder. Those
    /// can't move without breaking installed copies, so they keep the old name while [`App::name`]
    /// is the one people read. `None`: [`App::name`].
    pub install_name: Option<&'static str>,
}

/// The developer of every app in the storytold organisation.
pub const DEVELOPER: &str = "ArtCraft";

/// Who the storytold organisation's Windows Installer packages name as their publisher.
pub const PUBLISHER: &str = "Learning Machines LLC";

impl App {
    /// An app with no former names and no icon.
    pub const fn new(id: &'static str, name: &'static str, tagline: &'static str, repo: &'static str) -> Self {
        Self {
            id,
            name,
            tagline,
            repo,
            former_ids: &[],
            former_names: &[],
            icon_png: None,
            accent: None,
            developer: DEVELOPER,
            app_id: None,
            update_key: None,
            publisher: PUBLISHER,
            install_name: None,
        }
    }

    /// The name of its install footprint ([`App::install_name`], else [`App::name`]).
    pub fn install_name(&self) -> &'static str {
        self.install_name.unwrap_or(self.name)
    }

    /// PSG patch: the names its macOS bundle may have, `<name>.app`: the install name first, then
    /// the display name when it differs. A renamed app finds a bundle under either name, so a
    /// release can rename its bundle without stranding copies installed under the old one.
    pub fn bundle_names(&self) -> impl Iterator<Item = String> + '_ {
        let display = (self.name != self.install_name()).then_some(self.name);
        std::iter::once(self.install_name()).chain(display).map(|n| format!("{n}.app"))
    }

    /// macOS bundle id, Flatpak id and Linux desktop-file id: [`App::app_id`], else
    /// `ai.storyteller.<id>`.
    pub fn bundle_id(&self) -> String {
        self.app_id.map_or_else(|| format!("ai.storyteller.{}", self.id), str::to_string)
    }

    pub fn releases_url(&self) -> String {
        format!("https://github.com/{}/releases", self.repo)
    }

    pub fn repo_url(&self) -> String {
        format!("https://github.com/{}", self.repo)
    }

    /// The app's page on getartcraft.com.
    pub fn website(&self) -> String {
        format!("https://getartcraft.com/apps/{}", self.id)
    }

    /// Asset stems this app's releases may use, current first.
    pub fn stems(&self) -> impl Iterator<Item = &'static str> + '_ {
        std::iter::once(self.id).chain(self.former_ids.iter().copied())
    }

    /// Display names this app's installers may have registered, current first, then the install
    /// name if it differs from them (PSG patch).
    pub fn names(&self) -> impl Iterator<Item = &'static str> + '_ {
        let install = self.install_name.filter(|n| *n != self.name && !self.former_names.contains(n));
        std::iter::once(self.name).chain(self.former_names.iter().copied()).chain(install)
    }

    /// Looks up an app in the Craft App Suite catalog by its id.
    pub fn by_id(id: &str) -> Option<&'static App> {
        crate::suite::by_id(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn former_names_follow_the_current_one() {
        let pdf =
            App { former_ids: &["printcraft"], former_names: &["PrintCraft"], ..App::new("pdfcraft", "PdfCraft", "PDFs", "storytold/pdfcraft") };
        assert_eq!(pdf.stems().collect::<Vec<_>>(), ["pdfcraft", "printcraft"]);
        assert_eq!(pdf.names().collect::<Vec<_>>(), ["PdfCraft", "PrintCraft"]);
        assert_eq!(pdf.bundle_id(), "ai.storyteller.pdfcraft");
        assert_eq!(pdf.releases_url(), "https://github.com/storytold/pdfcraft/releases");
        assert_eq!(pdf.install_name(), "PdfCraft");
    }

    #[test]
    fn a_renamed_app_keeps_its_install_name() {
        let app = App { install_name: Some("PSG PDF"), former_names: &["PSG PDF Suite"], ..App::new("psg-pdf", "Pagewise", "PDFs", "o/psg-pdf") };
        assert_eq!(app.install_name(), "PSG PDF");
        assert_eq!(app.names().collect::<Vec<_>>(), ["Pagewise", "PSG PDF Suite", "PSG PDF"]);
        assert_eq!(app.bundle_names().collect::<Vec<_>>(), ["PSG PDF.app", "Pagewise.app"]);
        let plain = App::new("photocraft", "PhotoCraft", "", "o/photocraft");
        assert_eq!(plain.bundle_names().collect::<Vec<_>>(), ["PhotoCraft.app"]);
        let listed = App { former_names: &["PSG PDF"], ..app };
        assert_eq!(listed.names().collect::<Vec<_>>(), ["Pagewise", "PSG PDF"]);
    }
}
