use plugins::prelude::*;

const BADGE_DELAY: Duration = Duration::from_secs(1);
const CLAIM_CONFIRMATION: &str =
    "This reward can only be claimed once per account. Continue at your own risk?";

#[part]
pub struct Rewards {
    #[skip]
    badges_pending: bool,
}

impl Rewards {
    pub fn draw(&mut self, ui: &mut Ui) {
        ui.group("Claim a reward", |ui| {
            ui.text("Use at your own risk. Each reward can only be claimed once per account.")
                .color(Color::RED);
            if ui
                .button("April Fools 2025 badges")
                .confirm(CLAIM_CONFIRMATION)
                .clicked()
                && !self.badges_pending
            {
                self.claim_april_badges();
            }
            if ui
                .button("Starter chest")
                .confirm(CLAIM_CONFIRMATION)
                .clicked()
            {
                Self::claim_product("chests", 0);
            }
            if ui
                .button("Blue cursed dragon")
                .confirm(CLAIM_CONFIRMATION)
                .clicked()
            {
                Self::claim_product("cursed_dragon_adoption", 0);
            }
            if ui
                .button("Purple cursed dragon")
                .confirm(CLAIM_CONFIRMATION)
                .clicked()
            {
                Self::claim_product("cursed_dragon_adoption", 1);
            }
        });
    }

    fn claim_april_badges(&mut self) {
        if self.badges_pending {
            return;
        }
        self.badges_pending = true;
        Outgoing::RequestABadge.send("oaerOr");
        Clock.after(BADGE_DELAY, |rewards: &mut Self| {
            Outgoing::RequestABadge.send("YhbgMp");
            rewards.badges_pending = false;
        });
    }

    fn claim_product(claim: &str, option: i32) {
        Outgoing::ClaimProduct.send((claim, option));
    }
}
