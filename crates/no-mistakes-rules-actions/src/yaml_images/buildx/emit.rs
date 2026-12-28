use super::super::{ImageVisit, ImageWalker, YamlImageEvent};
use super::driver_opts::DriverOpts;
use super::{Driver, Site, BUILDX_ROOTLESS};

impl<F: FnMut(YamlImageEvent<'_>) -> ImageVisit> ImageWalker<'_, F> {
    /// Named images are judged for every driver. An unreadable option matters
    /// only when the driver may run a BuildKit image.
    pub(super) fn emit_options(
        &mut self,
        site: &Site,
        key: &'static str,
        opts: &DriverOpts,
        driver: Driver,
        part: &mut usize,
    ) {
        let unreadable = (driver != Driver::NoImage).then_some(&opts.unreadable);
        for image in opts.images.iter().chain(unreadable.into_iter().flatten()) {
            self.emit_part(site, *part, key, Some(image));
            *part += 1;
        }
        if driver != Driver::NoImage && opts.images.is_empty() {
            for value in &opts.rootless_unreadable {
                self.emit_part(site, *part, BUILDX_ROOTLESS, Some(value));
                *part += 1;
            }
        }
    }

    pub(super) fn emit_part(
        &mut self,
        site: &Site,
        part: usize,
        key: &'static str,
        image: Option<&str>,
    ) {
        self.emit(site.node, part, key, image, site.alias_line, site.line);
    }
}
