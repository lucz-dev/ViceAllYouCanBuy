# Credits and asset origins

Vice All You Can Buy 0.2.0 is a community modification distributed under [GPL-3.0-or-later](LICENSE). The following sources retain their respective notices. The [original PandaMart notice](UPSTREAM-NOTICE.txt) describes its upstream package, including files that are absent from this project.

- [PandaMart v6](https://github.com/Leering/PandaMart/tree/v6), Copyright (c) 2026 Leering. The selected Rust modules, inventory mapping, garage settings and marker logic are adapted from the code listed under the [MIT license](LICENSE-PandaMart-MIT.txt) in the upstream notice.
- [PandaMart v6.5](https://github.com/Leering/PandaMart/tree/af79bace076ef6e28c2c4994d19ee55565849b91), Leering and contributors. The wallet checks, pickup and clearance logic, properties and phone surface integration draw on this GPL version. Changes include a separate event bridge, Luau controls, native phone rendering, local prices and a per-save ownership ledger.
- [VODKA](https://github.com/skuza-oss/vodka) by skuza, derived from larp and VIctory by Marvisak and contributors. See [LICENSE-VODKA.txt](LICENSE-VODKA.txt).
- [VISE](https://github.com/letilav0/VISE) by letilav0 supplies the Luau runtime, UI kit and SDK. The [vehicle and point of interest catalogues](https://github.com/letilav0/VISE/tree/16a8d19a091af3adb9a4890d055df29f83554feb/plugins/vise-menu/src) informed the Übermacht inventory and location. See [LICENSE-VISE.txt](LICENSE-VISE.txt).
- Garage coordinates are credited in [PandaMart](https://github.com/Leering/PandaMart/blob/v6/apps/larp/src/shopentry.rs) to CptnTrainer, upstream GTAVIMap, under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The selected locations are reformatted for Luau, grouped and sorted by price. Diablo Roofing has a local price estimate.
- [Kerosene](https://github.com/ACDevkit/Kerosene) and [vicerpf](https://github.com/0x000NULL/vicerpf) aided local trim selection and model checks.
- [Montserrat SemiBold](https://github.com/JulietaUla/Montserrat/tree/555facfb2a18c72c3c0380f0d9c0f060453a9058), Copyright 2024 The Montserrat.Git Project Authors, is distributed unmodified under the [SIL Open Font License 1.1](scripts/vice_market_assets/OFL-Montserrat.txt).

## Images

The 25 phone catalogue captures and 12 supplemental garage images come from Leering's [PandaMart v6](https://github.com/Leering/PandaMart/releases/tag/v6). See the [catalogue sources](assets/catalog/origins.csv) and [garage sources and square crops](scripts/vice_estates_photos/origins.csv) for names and SHA-256 digests. The upstream MIT file list does not explicitly cover screenshots. Credit for the captures belongs to their creators. Game imagery and marks remain with their respective owners.

The [Fly & Float and Palma Realty icons](assets/icons) were drawn for this project. The previews use the mod's own phone renderer and sample selections.
