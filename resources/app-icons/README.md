# macOS icon artwork

`mac-source.png` is the unchanged original 512px pencil artwork: background #444444,
white glyph, plate bounds [51,51,461,461]. `layout.json` stores source pixel crops.
The source has no embedded profile; its SVG-derived RGB values are treated as sRGB.

```sh
swift scripts/prepare-macos-icons.swift resources/app-icons/layout.json
swift scripts/macos-icon.swift build resources/app-icons/AppIcon.iconset src-tauri/icons Textpad
swift scripts/macos-icon.swift verify resources/app-icons/AppIcon.iconset src-tauri/icons Textpad
```

Run from the repository root on macOS with Xcode. All ten PNG slots are generated
from the fixed source, never from previous output. The 1024px slot is upscaled from
the existing source; it does not introduce additional detail.

16/32pt @1x use full-bleed backgrounds and fit the glyph in the central 80%,
with about 10% inner padding per edge. Other slots retain the original plate and
glyph proportions, placing the plate within the central 80% of the canvas (10%
transparent outer padding). The tiny antialiased outer edge of @1x artwork is
capped at alpha 239/255 to avoid the macOS 27 white-frame treatment; no empty border
is added. OS normalization may change the displayed outer margin.

PNG output explicitly uses sRGB, without a PNG decode/encode round trip that can
introduce incorrect gAMA=2.2. The helper validates metadata, largest-first ICNS
ordering, ARGB RLE small entries, native decoding and catalog rendering. Assets.car
and CFBundleIconName register the per-size artwork. Windows/Linux PNG/ICO and the
web favicon are independent and remain unchanged.

Xcode 27 actool converts entirely neutral artwork into Gray/gamma22 catalog
entries. On this Mac, those entries gained a light frame and shrank the artwork;
the same ICNS decoded correctly. One opaque background pixel per PNG uses
(68,68,69) instead of (68,68,68), keeping the catalog RGB/sRGB. All other background
pixels, the white pencil and alpha are unchanged by this encoding workaround.
Native validation rejects the unmodified grayscale catalog and passes with it.
