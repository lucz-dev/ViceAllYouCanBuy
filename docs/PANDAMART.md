# Vehicle comparison with PandaMart v6.6

The [v6.6 table](https://github.com/Leering/PandaMart/blob/v6.6/apps/larp/src/vehicles.tsv) contains 147 distinct identifiers. Comparing them with our 76 showroom models and 9 Fly & Float models yields **82 shared**, **65 only in PandaMart's table** and **3 only in our catalogue** (`reblagts`, `sentinelclassic2`, `zion2`). The v6.5 and v6.6 tables contain the same model names. This is a comparison of identifiers. It does not establish that every model can be bought or delivered.

| Missing here | Model identifiers |
| --- | --- |
| [Watercraft](https://github.com/Leering/PandaMart/blob/v6.6/apps/larp/src/shopwater.rs) | submersible, yakuruna, dibnah |
| [Helicopters](https://github.com/Leering/PandaMart/blob/v6.6/apps/larp/src/shopphone.rs) | buzzard, cargobob, maverick, polmav, seasparrow, supervolito, swift, valkyrie, volatus |
| Planes | lazer, jet |
| Other entries, including road, service and special vehicles | airbus, airtug, akane, ambulance, benson, biff, blazer4, bmx, boxville, bulldozer, burrito, caddy, cheetah2, coach, contender, cruiser, dominator7, dominator9, dump, elegy, firetruk, forklift, gauntlet5, hauler, hellion, impaler6, journey, jugular, manana, mule, outlaw, packer, patriot3, raiden, rhino, riot, ripley, rubble, rumpo, scorcher, speedo, stockade, tiptruck, toros, towtruck, tribike, tulip2, vectre, verus, xls, yosemite |

PandaMart's [hangar](https://github.com/Leering/PandaMart/blob/v6.6/apps/larp/src/shophangar.rs) excludes the large airliner `jet` because it exceeds the apron size. Its [cruise ship](https://github.com/Leering/PandaMart/blob/v6.6/apps/larp/src/shopcruise.rs) uses a separate scripted vessel outside the 147-row table. Neither is counted in our current catalogue.
