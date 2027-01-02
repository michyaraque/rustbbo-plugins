# Look price

Click an avatar in a room. The user panel shows up to three items per page, with the lowest current offer and the average reported by the marketplace, in credits. Arrows change pages. Folding the section pauses new requests.

A bundle counts once. The total covers identified items only. A subtotal shows how many have a current price. Historical averages never replace missing offers. An ellipsis means a price is pending. After the final retry has waited 15 seconds without a reply the item shows “No response”.

Credit requests take priority. Unanswered items retry after 5 and 10 seconds, then back off for a minute. Refreshes keep the last known quote until an answer arrives. The plugin never buys anything.

NFT items are counted separately. Emerald prices come only from marketplace offers matching the product code or its nft_ variant. The plugin reads incoming offer lists without changing them. It does not send untagged NFT statistics requests.

## Optional USD pricing

Immutable is off by default. In the plugin settings, turn on **Show Immutable prices in USD** to enable it. Turning it off clears cached USD quotes and stops new external requests. Credit and emerald prices continue to work.

Immutable receives a GET request with product codes only. The request does not contain the player name, room or avatar figure. USD prices show the lowest listing, or the last sale explicitly labelled when no listing is available. These values never contribute to credit or emerald totals. An unavailable service and an empty collection result are separate states.

## Sources and testing

The icon was drawn for this plugin. The two catalog images are cropped screenshots of earlier Look Price builds running in Rustbbo. The second shows optional Immutable pricing. Prices are examples from the time of capture.

Garment IDs and product codes come from the Rustbbo 1.8.0 client catalog. On room entry, clothing details are read in batches of at most 150 every 50 ms; prices appear when the catalog is ready, including for newly added garments. The client metadata identifies NFT clothing. The marketplace decoder, JSON reader and Immutable lookup are adapted from plugins/furni-price. Unknown garments are excluded.

Run cargo plugin check and cargo plugin dev from this directory. The mixed-panel test uses simulated replies.
