# Brand

`favicon.svg` is the Tennos Path mark, a double diamond drawn for this project, with thicker
lines so it stays readable in a browser tab. `apple-touch-icon.png` is the same drawing at
180×180. The logo in the header is the `Logo` component, in `src/components/Icons.tsx`.

It uses no game art, so the repository's MIT license covers it.

The app icons come from the same drawing (`rsvg-convert`):

- `icon-192.png` and `icon-512.png`: `favicon.svg`, for the manifest and the install prompt;
- `icon-maskable-192.png` and `icon-maskable-512.png`: `icon-maskable.svg`, the mark smaller
  and on a full background, inside the area Android keeps when it crops the icon to its
  shape.

To redraw them: `rsvg-convert -w 512 -h 512 favicon.svg -o icon-512.png`, and the same for
each size and file.
