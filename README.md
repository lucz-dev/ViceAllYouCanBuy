# Vice All You Can Buy

Visit a showroom, talk to an employee and take a closer look at your next car. Buy a home, run a business or pick up a plane straight from your in-game phone.

**[Download v0.2.0 for Windows x64](https://github.com/lucz-dev/ViceAllYouCanBuy/releases/tag/v0.2.0)** · [Installation](#installation) · [Vehicle pickup](#boat-and-plane-pickup) · [Known issues](#known-issues)

![Fly & Float showing the Squalo and Palma Realty showing Bayside Apartment](previews/wake-keys.png)

## What's in the catalogue

| Where to shop | Listings | Unique items |
| --- | --- | ---: |
| Marlin Motors, Sunrise Autos, Status Auto Imports and Übermacht Dealers | 67 cars and 9 motorcycles | 76 |
| Fly & Float | 4 boats and 5 planes | 9 |
| Palma Realty | 5 homes, 1 hangar and 5 businesses | 11 |
| Vice City Real Estate, the game's original app | 20 standalone garages | 20 |

The catalogue covers **85 unique vehicles** and **31 properties**. Some dealers share models, giving 82 showroom offers. These counts include the Status Auto Imports inventory and garages subject to the game's eligibility checks. See [the full showroom list](docs/CATALOGUE.md) and [phone listings](src/offers.txt).

## Known issues

- **Status Auto Imports** still works inconsistently. Vehicle previews and purchases there may fail.
- **Map sidebar** is missing the added property and dealership entries even when their pins are visible on the map. Use the dealership GPS menu or **Set GPS** on a phone listing to navigate.
- The original real estate app controls garage eligibility. An offer may be absent if the garage is already owned or the game rejects the listing.

## Compatibility

This first public build targets **Windows x64**, game build **1.0.2.1** in **Story Mode**, [VODKA 0.7.7](https://github.com/skuza-oss/vodka) and [VISE 0.8.0](https://github.com/letilav0/VISE). The interface is in English. Other versions are unverified. Bring your own game installation, VODKA and VISE.

## Installation

1. Close the game. Back up your story saves and, when updating, `VODKA/data/vice-all-you-can-buy/`.
2. Enable native mods, VISE, `plugins/vise-luau.asi` and the overlay (`enable_overlay = true`). Keep the matching VISE UI kit in `scripts/lib/`. Move older showroom_demo or PandaMart phonemod plugins and scripts out of the active folders to avoid conflicts.
3. Download **Vice-All-You-Can-Buy-0.2.0.zip** from [Releases](https://github.com/lucz-dev/ViceAllYouCanBuy/releases/tag/v0.2.0). Extract it and merge its **mods**, **plugins** and **scripts** folders into the directory containing `vodka.exe`. Keep all three folders from the same version.
4. Load a story save outside a mission. Open the phone to find **Fly & Float** and **Palma Realty** or press **8** for dealership directions. If only one tile is free, move focus off the added tile and back to switch apps.

```text
VODKA/
  mods/vice_all_you_can_buy.dll
  plugins/vice-shop-events.asi
  scripts/
    vice_all_you_can_buy.luau
    vice_estates.luau
    vice_market.luau
    vice_estates_photos/
    vice_market_assets/
```

## Showrooms

Press **8**, pick a dealership and walk inside. Close your phone and face an employee within six metres. Press **6** or hold **LT / L2** and press **Y / Triangle**. Choose **View vehicles**.

| Action | Keyboard | Controller |
| --- | --- | --- |
| Change category | W / S | D-pad up / down |
| Browse models | Q / E | D-pad left / right or shoulder buttons |
| Orbit the preview | Arrow keys | Right stick |
| Select / back | Enter / Backspace | A / B or Cross / Circle |

Leave a personal garage space free. Select **Buy** and confirm the price. After garage confirmation, request delivery from **My Vehicles → Garage**. Check your balance and inventory before retrying an interrupted order.

## Phone apps

![Fly & Float and Palma Realty home screen icons](previews/icons.png)

Use **Q / E** or left and right on the D-pad to switch tabs, **W / S** or up and down to select a row, **Enter / A** for details and **Backspace / B** to go back. Purchases require being on foot outside missions. Confirmations start on **Cancel**.

### Boat and plane pickup

1. For planes, buy **Northern Airfield** under **Palma Realty → Hangar**. This unlocks aircraft purchases. Boats have no hangar requirement.
2. Open **Fly & Float → Boats** or **Planes** and buy the model you want. Choose an **Owned** model and select **Set GPS**.
3. Go to **Dalton Island marina** for boats (within 35 m of the waypoint) or **Northern Airfield** for planes (within 85 m). Get out of your vehicle and leave the launch area clear.
4. Reopen the same listing, select **Pick up here** and wait for **Your vehicle is ready**. Look by the water or on the runway. If pickup is blocked, check for a nearby copy of that model or other obstructions. Remote delivery is unavailable for boats and planes.

![Buying the hangar and collecting an owned Shamal](previews/collection.png)

### Homes and businesses

Open a home in **Palma Realty** and use **← / →** or the D-pad to switch between exterior and interior photos. At an owned home's door, use **Enter or leave**. Businesses earn income per in-game day. Open an owned business and choose **Collect** when earnings are available.

![Bayside Apartment exterior and interior](previews/gallery.png)

These previews come from the mod's phone renderer with sample selections. The game places the resulting screens inside the handset.

## Troubleshooting and removal

Check `vise.log` and `data/vice-all-you-can-buy.log` in the VODKA folder if an app or dealership fails to open. Keep the mod's data directory with its matching story save. To uninstall, close the game and move only the mod files and two asset folders listed above out of VODKA. Removing the mod does not reverse purchases.

## Source and credits

[Source for this release](https://github.com/lucz-dev/ViceAllYouCanBuy/archive/refs/tags/v0.2.0.zip) · [Build guide](docs/BUILD.md) · [Credits and asset origins](CREDITS.md) · [GPL-3.0-or-later](LICENSE)

Independent community mod. Third-party components retain their original terms.
