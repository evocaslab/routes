# Brand book: routes

routes is a shared Rust library of EvoCASLab (with a TypeScript twin in `ts/`). It has a generated letter mark and
follows the lab's umbrella brand.

The machine-readable part is [brand/brand.yaml](brand/brand.yaml).

## Name

**routes**, always lower-case, in text and in code (`routes = { git = ... }`, `use routes::...`). A route is a named
address; the library keeps every address of an app in one table.

## One sentence

Declare every URL of an app once, by name, and build each link, with its prefix and origin, in one place.

## Audience

Developers of Rust (and Vue/Vite) web apps who want no URL literals scattered through the code.

## Logo and colours

The logo is a generated letter mark: the letters RO on a hexagon in the family accent colour, and the letter R alone
at small sizes. Nobody drew it: [brandforge](https://github.com/evocaslab/brandforge) makes it, the wordmark, the
icons and the colour tokens in [`brand/generated/`](brand/generated/) from the `mark:` line of
[`brand/brand.yaml`](brand/brand.yaml). After a change there, run `brandforge build .` and commit what it wrote. This
needs a brandforge that knows `mark:` (0.4.0 or a build from its main branch).

Colours and fonts are the EvoCASLab umbrella ones.

## Voice

Plain and exact, short sentences, no hype. Name the type, the call and the behaviour.
