# Proposal: safe marketplace offers API (Rustbbo)

Status: proposed, not implemented in the client yet. Needed for Agent to list, relist and cancel marketplace offers with explicit confirmation.

## Why not raw packets
`MakeOffer` and `CancelMarketplaceOffer` are real account actions involving credits and items. The current `Market` API is read-only by design (`Shop` permission), and `Packets` must not be used for this. A dedicated, gated and confirmable API is safer and testable.

## API additions (area `Market`)

```rust
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnOffer {
    pub offer_id: i32,
    pub class: String,      // furni class name when known, else empty
    pub name: String,       // display name when known
    pub type_id: i32,       // furni type id
    pub price: i32,         // credits
    pub quantity: i32,      // usually 1; stacks may be more
    pub state: i32,         // 1 active, 2 sold, 3 expired
    pub minutes_left: i32,  // time left before expiry
}

#[plugin_macros::calls(Market)]
pub trait MarketHost {
    // existing: ask, ask_prices, ask_sales ...

    /// Asks for your active offers. They arrive in the event `market_own_offers`.
    #[needs(Shop)]
    #[while_drawing]
    fn ask_own_offers(&mut self);

    /// Puts a furni of your inventory on sale for this price.
    /// Opens no dialog: it only works right after the player clicks a button of the plugin.
    #[needs(MarketOffer)]
    fn list(&mut self, furni: i32, price: i32) -> bool;

    /// Cancels one of your offers. It only works right after the player clicks a button of the plugin.
    #[needs(MarketOffer)]
    fn cancel(&mut self, offer_id: i32) -> bool;

    /// Changes the price of one of your offers (cancel + list server side when possible).
    #[needs(MarketOffer)]
    fn relist(&mut self, offer_id: i32, price: i32) -> bool;
}
```

Events:
- `market_own_offers(&OwnOffers { offers: Vec<OwnOffer> })` after `ask_own_offers`.
- `market_offer_result(&OfferResult { ok: bool, reason: String, offer_id: i32 })` after `list/cancel/relist` (the hotel's offer confirmation packet).

## Permission

`market_offer = "market_offer"` — "Sell your furniture and cancel or change your marketplace offers, only after you confirm it in the plugin window." Shown in red before install. It does not allow buying or spending credits. `list/cancel/relist` succeed only in the frame right after a click inside a plugin window (same guard as `FloorEditor.save`), so a background timer cannot silently sell items.

## Protocol mapping

- `GetMarketplaceOwnOffers` -> `MarketplaceOwnOffers` (already in `crates/proto/src/messages/marketplace/offers.rs`); map `OwnOffer` rows to `OwnOffer`.
- `MakeOffer` with `OfferItem::Floor` from the owned furni id, price and quantity 1; reply arrives as `MarketplaceMakeOfferResult` / `MarketplaceOfferResult`.
- `CancelMarketplaceOffer` with offer id; reply `MarketplaceCancelOfferResult`.
- `relist`: if the hotel has no single relist packet, cancel then list after a short delay, keeping the same guards and returning combined result.

## Agent flow with confirmation buttons

1. Player: "sell my extra throne for 50 credits".
2. Agent locates the furni in inventory, asks prices if needed, shows a card:
   "Throne x1 - list for 50 cr (average 48, lowest 45) [Confirm listing] [Cancel]".
3. Player clicks Confirm listing (a click in Agent's window).
4. Agent calls `Inventory` to find the furni id and `Market.list(id, 50)` in that click; shows the hotel result in the chat ("Listed. Offer #1234", or why it failed).
5. "Cancel my offer for 50" -> Agent asks `Market.ask_own_offers`, shows the offer card with [Cancel offer] [Reprice to 45] buttons; each confirmation calls `Market.cancel/relist`.

## Testing
- `plugins::testing` fake world: `client.in_market_offers(...)`, `client.market_offer_result(...)`, asserts `client.did(|| Market.list(...))`; guards: order refused when no click in the plugin window; permission test checks `market_offer` is required.
- Unit round trips for the new protocol parsers/writers and mapping rows.

## Rollout
- Ship the API and permission in Rustbbo first (PR to `michyaraque/rustbbo`), then enable the Agent card and permission `market_offer` in `rustbbo-plugins`.
