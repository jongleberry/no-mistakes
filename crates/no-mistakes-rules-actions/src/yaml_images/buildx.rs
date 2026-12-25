//! The BuildKit images that `docker/setup-buildx-action` pulls.

mod driver_opts;

use super::{alias_line_of, ImageVisit, ImageWalker, YamlImageEvent};
use driver_opts::DriverOpts;

/// `bkimage.DefaultImage` in docker/buildx.
pub const BUILDKIT_DEFAULT_IMAGE: &str = "moby/buildkit:buildx-stable-1";
const BUILDKIT_ROOTLESS_IMAGE: &str = "moby/buildkit:buildx-stable-1-rootless";

/// Event keys. A `driver-opts` or `append` event holds a named image, an
/// expression that may name one, or nothing when the value is not readable.
pub const BUILDX_OPTS: &str = "driver-opts";
pub const BUILDX_APPEND: &str = "append";
pub const BUILDX_DEFAULT: &str = "buildx-default";
pub const BUILDX_APPEND_DEFAULT: &str = "buildx-append-default";
/// The image of this event is the `driver` expression, not an image.
pub const BUILDX_DRIVER: &str = "buildx-driver";
pub const BUILDX_APPEND_DRIVER: &str = "buildx-append-driver";

#[derive(Clone, Copy, PartialEq)]
enum Driver {
    DockerContainer,
    Kubernetes,
    /// `docker`, `remote`, and `cloud` run no BuildKit image.
    NoImage,
    Expression,
}

impl Driver {
    fn default_image(self, opts: &DriverOpts) -> &'static str {
        if self == Self::Kubernetes && opts.rootless {
            BUILDKIT_ROOTLESS_IMAGE
        } else {
            BUILDKIT_DEFAULT_IMAGE
        }
    }
}

struct Site {
    node: usize,
    alias_line: Option<usize>,
    line: usize,
}

impl<F: FnMut(YamlImageEvent<'_>) -> ImageVisit> ImageWalker<'_, F> {
    pub(super) fn inspect_buildx(&mut self, step: usize, step_alias: Option<usize>) {
        let doc = self.document;
        let Some(uses) = doc.field(step, "uses") else {
            return;
        };
        let is_buildx = doc.scalar(uses).is_some_and(|uses| {
            uses.trim().split_once('@').is_some_and(|(action, _)| {
                action.eq_ignore_ascii_case("docker/setup-buildx-action")
            })
        });
        if !is_buildx {
            return;
        }
        let with = doc.field(step, "with");
        let with_alias = with.and_then(|with| alias_line_of(doc, with, step_alias));
        let input = |name| with.and_then(|with| Some((with, doc.field(with, name)?)));
        let site = |name, fallback: &Site| match input(name) {
            Some((with, node)) => Site {
                node,
                alias_line: alias_line_of(doc, node, with_alias.or(step_alias)),
                line: doc.field_line(with, name).unwrap_or(fallback.line),
            },
            None => Site { ..*fallback },
        };
        let uses_site = Site {
            node: step,
            alias_line: step_alias,
            line: doc.field_line(step, "uses").unwrap_or(doc.nodes[step].line),
        };
        let driver_text = input("driver")
            .and_then(|(_, node)| doc.scalar(node))
            .map_or("", str::trim);
        let driver = match driver_text {
            "" | "docker-container" => Driver::DockerContainer,
            "kubernetes" => Driver::Kubernetes,
            text if text.contains("${{") => Driver::Expression,
            _ => Driver::NoImage,
        };

        let opts_site = site(BUILDX_OPTS, &uses_site);
        let mut opts = DriverOpts::default();
        let mut readable = true;
        if input(BUILDX_OPTS).is_some() {
            if let Some(text) = doc.scalar(opts_site.node) {
                if !self.charge(text.lines().count()) {
                    return;
                }
                text.lines().for_each(|line| opts.add(line));
            } else {
                readable =
                    doc.mapping(opts_site.node).is_none() && doc.sequence(opts_site.node).is_none();
            }
        }
        let mut part = 0;
        self.emit_options(&opts_site, BUILDX_OPTS, &opts, driver, &mut part);
        if !readable {
            self.emit_part(&opts_site, part, BUILDX_OPTS, None);
        } else if opts.names_no_image() {
            match driver {
                Driver::Expression => {
                    let driver_site = site("driver", &uses_site);
                    self.emit_part(&driver_site, part, BUILDX_DRIVER, Some(driver_text));
                }
                Driver::NoImage => {}
                _ => self.emit_part(
                    &uses_site,
                    0,
                    BUILDX_DEFAULT,
                    Some(driver.default_image(&opts)),
                ),
            }
        }
        if input(BUILDX_APPEND).is_some() {
            let append_site = site(BUILDX_APPEND, &uses_site);
            self.inspect_append(&append_site, driver, driver_text);
        }
    }

    /// `append` is a YAML string listing further nodes, each with its own
    /// options; a node without `image=` runs the default image.
    fn inspect_append(&mut self, site: &Site, driver: Driver, driver_text: &str) {
        let doc = self.document;
        let Some(text) = doc.scalar(site.node).map(str::trim) else {
            if doc.mapping(site.node).is_some() || doc.sequence(site.node).is_some() {
                self.emit_part(site, 0, BUILDX_APPEND, None);
            }
            return;
        };
        if text.is_empty() || !self.charge(text.lines().count()) {
            return;
        }
        let Ok(serde_yaml::Value::Sequence(nodes)) = serde_yaml::from_str(text) else {
            if driver != Driver::NoImage {
                let expression = text.contains("${{").then_some(text);
                self.emit_part(site, 0, BUILDX_APPEND, expression);
            }
            return;
        };
        let mut part = 0;
        for node in &nodes {
            // An item that is one expression may set any option.
            if let Some(expression) = node.as_str().filter(|item| item.contains("${{")) {
                if driver != Driver::NoImage {
                    self.emit_part(site, part, BUILDX_APPEND, Some(expression));
                    part += 1;
                }
                continue;
            }
            let mut opts = DriverOpts::default();
            match node.get(BUILDX_OPTS) {
                Some(serde_yaml::Value::Sequence(lines)) => {
                    for line in lines.iter().filter_map(serde_yaml::Value::as_str) {
                        opts.add(line);
                    }
                }
                Some(serde_yaml::Value::String(line)) => opts.add(line),
                _ => {}
            }
            self.emit_options(site, BUILDX_APPEND, &opts, driver, &mut part);
            if opts.names_no_image() {
                let (key, image) = match driver {
                    Driver::NoImage => continue,
                    Driver::Expression => (BUILDX_APPEND_DRIVER, driver_text),
                    _ => (BUILDX_APPEND_DEFAULT, driver.default_image(&opts)),
                };
                self.emit_part(site, part, key, Some(image));
                part += 1;
            }
        }
    }

    /// Named images are judged for every driver. An unreadable option matters
    /// only when the driver may run a BuildKit image.
    fn emit_options(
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
    }

    fn emit_part(&mut self, site: &Site, part: usize, key: &'static str, image: Option<&str>) {
        self.emit(site.node, part, key, image, site.alias_line, site.line);
    }
}
