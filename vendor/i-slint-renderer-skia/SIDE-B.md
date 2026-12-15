# Side B renderer changes

Base package [i-slint-renderer-skia 1.19.1](https://crates.io/crates/i-slint-renderer-skia/1.19.1), from [Slint commit 5d235f5](https://github.com/slint-ui/slint/tree/5d235f5fbf237c74d18c1c6af4dd1821fe46acd0/internal/renderers/skia). The root Cargo patch selects this copy. The upstream SPDX headers and the license texts in LICENSES are retained. Registry cache metadata and the package-local lockfile are omitted. See the root Cargo.lock for resolved dependencies.

Side B changes are confined to the renderer entry point, item painting, and the new liquid.rs, lens.sksl and contrast.sksl files. They provide optional local refraction, pointer highlights, adaptive foreground ink, high quality scaling of artwork, and stable, center-anchored vector icon sampling. See docs/GLASS.md in the source distribution for the material contract and regression tests. Other applications that do not call liquid::enable() retain the default backdrop filter.
