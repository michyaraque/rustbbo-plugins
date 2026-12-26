use plugins::prelude::*;

#[plugin]
struct InstantWalk;

#[events]
impl Events for InstantWalk {
    fn walk(&mut self, step: &mut Walk) {
        if let Some(me) = Me.user() {
            me.walk_ahead(&me.way_to(step.tile));
        }
    }
}

#[cfg(test)]
mod tests {
    use plugins::testing::Client;

    use super::*;

    #[test]
    fn your_avatar_goes_to_the_clicked_tile_at_once() {
        let mut client = Client::with(InstantWalk);
        let step = client.walk((4, 7));
        let me = client.me();
        assert!(!step.is_cancelled() && step.tile == (4, 7).into());
        assert!(client.did(|| me.walk_ahead(&me.way_to((4, 7)))));
        assert_eq!(client.done().len(), 1);
    }
}
