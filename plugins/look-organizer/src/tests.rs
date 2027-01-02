use plugins::testing::Client;

use super::*;
use crate::catalog::Kind;

fn hat(number: u32, kind: Kind, is_favourite: bool) -> Hat {
    Hat { number, areas: 1, kind, is_favourite, is_mine: true, size: (0, 0) }
}

fn numbers(groups: &[(Group, Vec<Hat>)]) -> Vec<Vec<u32>> {
    groups.iter().map(|(_, hats)| hats.iter().map(|hat| hat.number).collect()).collect()
}

#[test]
fn the_favourites_of_every_kind_go_on_top() {
    let hats = [
        hat(1, Kind::Normal, true),
        hat(2, Kind::Nft, false),
        hat(3, Kind::Nft, false),
        hat(4, Kind::Rare, false),
        hat(5, Kind::Limited, true),
        hat(6, Kind::Rare, false),
        hat(1024, Kind::Club, false),
        hat(7, Kind::Nft, true),
    ];
    let of = |filter, first, age| numbers(&grouped(&hats, filter, first, age));
    assert_eq!(of(Filter::All, First::Bought, Age::Newest), [vec![7, 5, 1], vec![3, 2], vec![6, 4], vec![1024]]);
    assert_eq!(of(Filter::All, First::Normal, Age::Oldest), [vec![1, 7, 5], vec![1024], vec![2, 3], vec![4, 6]]);
    assert_eq!(of(Filter::Favourites, First::Club, Age::Newest), [vec![1], vec![7], vec![5]]);
    let rares = grouped(&hats, Filter::Only(Group::Rare), First::Bought, Age::Newest);
    assert_eq!(numbers(&rares), [vec![5, 6, 4]]);
}

#[test]
fn without_sections_the_next_kind_goes_on_in_the_same_line() {
    let hats: Vec<Hat> = (1..=5).map(|number| hat(number, if number > 3 { Kind::Nft } else { Kind::Rare }, false)).collect();
    let groups = grouped(&hats, Filter::All, First::Bought, Age::Newest);
    let tall = |has_titles| Shelf::new(&groups, has_titles, false).farthest() + shelf::HEIGHT;
    assert_eq!((tall(false), tall(true)), (shelf::HEIGHT, shelf::HEIGHT));
    let many: Vec<Hat> = (1..=60).map(|number| hat(number, if number > 31 { Kind::Nft } else { Kind::Rare }, false)).collect();
    let groups = grouped(&many, Filter::All, First::Bought, Age::Newest);
    assert_eq!(Shelf::new(&groups, false, false).farthest(), 10 * 50 - shelf::HEIGHT);
    assert_eq!(Shelf::new(&groups, true, false).farthest(), 11 * 50 + 2 * shelf::TITLE - shelf::HEIGHT);
}

const SOLD: [(&str, &str, &str, &[u32]); 8] = [
    ("clothing_nftsilkbandana", "Silk bandana", "", &[5866]),
    ("clothing_birdmask", "Bird mask", "nft2022", &[5867]),
    ("clothing_r22_crown", "Crown", "", &[6052]),
    ("clothing_ltd21_wings", "Wings", "", &[5364, 5365]),
    ("clothing_goldpack2", "Gold pack", "clothing", &[3574]),
    ("clothing_r25_habubu", "Habubu", "", &[6500]),
    ("clothing_r2d2", "clothing_r2d2 name", "", &[3843]),
    ("clothing_copy", "Another crown", "", &[6052]),
];

fn hotel_sells(client: &mut Client<LookOrganizer>) {
    let class = |(code, name, ..): (&str, &str, &str, &[u32])| FurniClass { code: code.to_owned(), name: name.to_owned(), ..FurniClass::default() };
    let details = |(.., line, garments): (&str, &str, &str, &[u32])| Some(FurniDetails { line: line.to_owned(), garments: garments.to_vec(), ..FurniDetails::default() });
    client.when(|| Furniture.classes(FurniKind::Clothing), SOLD.map(class).to_vec());
    let codes = SOLD.map(|(code, ..)| code.to_owned());
    client.when(|| Furniture.details(&codes), SOLD.map(details).to_vec());
}

#[test]
fn the_kind_and_the_name_of_what_is_sold_come_from_the_hotel() {
    let mut client = client(LookOrganizer::default());
    client.command("clothes");
    client.wait(Duration::from_millis(200));
    let catalog = &client.plugin().catalog;
    let kind = |number| catalog.kind(&GarmentChoice { number, colors: 1, needs_club: false, is_sold: true });
    assert_eq!([5866, 5867].map(kind), [Kind::Nft; 2]);
    assert_eq!([5364, 5365].map(kind), [Kind::Limited; 2]);
    assert_eq!([6052, 3574].map(kind), [Kind::Rare; 2], "an old one does not say it in its code");
    assert_eq!([6500, 3843, 1].map(kind), [Kind::Redeemed; 3]);
    assert_eq!([6052, 3843, 1].map(|number| catalog.name(number)), [Some("Crown"), None, None]);
}

fn client(plugin: LookOrganizer) -> Client<LookOrganizer> {
    let mut client = Client::with(plugin);
    client.is_in_the_club(Club::Vip);
    hotel_sells(&mut client);
    let choice = |number, is_sold| GarmentChoice { number, colors: 1, needs_club: false, is_sold };
    let gender = Me.user().map_or(Gender::Male, |me| me.look.gender);
    client.when(|| Looks.garments(LookPart::Hat, gender), vec![choice(1006, false), choice(5866, true), choice(6052, true)]);
    client.when(|| Looks.colors(LookPart::Hat), vec![GarmentColor { number: 61, color: Color::WHITE, needs_club: false }]);
    client
}

#[test]
fn it_opens_in_the_place_of_the_editor_only_while_the_player_wants() {
    let opens = |client: &mut Client<LookOrganizer>| client.happens(Opening::new(Page::LookEditor)).is_cancelled();
    assert!(opens(&mut client(LookOrganizer::default())));
    assert!(!opens(&mut client(LookOrganizer { replaces_editor: false, ..LookOrganizer::default() })));
}

#[test]
fn only_the_redeemed_clothes_that_are_yours_are_shown() {
    let mut client = client(LookOrganizer { owned: Some(vec![5866]), ..LookOrganizer::default() });
    client.command("clothes");
    let numbers: Vec<u32> = client.plugin().garments().iter().map(|hat| hat.number).collect();
    assert_eq!(numbers, [1006, 5866]);
}

#[test]
fn what_the_player_does_not_have_is_shown_only_when_asked() {
    let mut client = client(LookOrganizer { owned: Some(vec![5866]), shows_missing: true, ..LookOrganizer::default() });
    client.command("clothes");
    let missing: Vec<u32> = client.plugin().garments().iter().filter(|hat| !hat.is_mine).map(|hat| hat.number).collect();
    assert_eq!(missing, [6052]);
}

#[test]
fn what_the_player_does_not_have_goes_last_and_together() {
    let missing = |number, kind| Hat { is_mine: false, ..hat(number, kind, false) };
    let hats = [missing(8, Kind::Nft), hat(1, Kind::Normal, false), missing(9, Kind::Rare), hat(2, Kind::Nft, false)];
    let of = |filter| numbers(&grouped(&hats, filter, First::Bought, Age::Newest));
    assert_eq!(of(Filter::All), [vec![2], vec![1], vec![9, 8]]);
    assert_eq!(of(Filter::Only(Group::Nft)), [vec![2], vec![8]]);
}

#[test]
fn nothing_is_saved_while_the_player_wears_what_they_do_not_have() {
    let mut look = boy(WORN);
    look.put_on(garment(LookPart::Hat, 6052));
    let saves = |owned: Vec<u32>| {
        let (changes, look, borrowed) = (changed(&boy(WORN), &look), look.clone(), [6052].into());
        let mut client = client(LookOrganizer { changes, look, borrowed, owned: Some(owned), ..LookOrganizer::default() });
        client.change_user("Me", |me| me.look = boy(WORN));
        client.plugin().save();
        client.did(|| Me.wear(&boy("hd-180-1.ch-3030-66.lg-270-82.ha-6052-61")))
    };
    assert_eq!((saves(vec![5866]), saves(vec![6052])), (false, true));
}

const WORN: &str = "hd-180-1.ch-3030-66.lg-270-82";

fn boy(figure: &str) -> Look {
    Look::new(figure, Gender::Male)
}

fn garment(part: LookPart, number: u32) -> Garment {
    Garment { part, number, colors: vec![61] }
}

fn changed(from: &Look, to: &Look) -> Changes {
    let mut changes = Changes::default();
    changes.note(from, to);
    changes
}

#[test]
fn saving_changes_only_what_the_player_changed() {
    let mut look = boy(WORN);
    look.put_on(garment(LookPart::Hat, 1006));
    look.put_on(garment(LookPart::Shirt, 220));
    let mut client = client(LookOrganizer { changes: changed(&boy(WORN), &look), look, ..LookOrganizer::default() });
    client.change_user("Me", |me| me.look = boy("hd-180-1.ch-3030-66.lg-280-64.sh-290-62"));
    client.plugin().save();
    assert!(client.did(|| Me.wear(&boy("hd-180-1.lg-280-64.sh-290-62.ha-1006-61.ch-220-61"))));
}

#[test]
fn a_window_closed_without_saving_forgets_what_was_tried_on() {
    let mut look = boy(WORN);
    look.put_on(garment(LookPart::Hat, 1006));
    let mut client = client(LookOrganizer { changes: changed(&boy(WORN), &look), look, ..LookOrganizer::default() });
    client.command("clothes");
    assert_eq!(client.plugin().look, client.me().look);
    assert!(client.plugin().changes.is_empty());
}

#[test]
fn a_name_goes_whole_in_two_lines_while_it_fits() {
    assert_eq!(board::in_lines("Sombrero Vaquero Claro", board::LETTERS), ["Sombrero Vaquero", "Claro"]);
    assert_eq!(board::in_lines("Hat", board::LETTERS), ["Hat"]);
    assert_eq!(board::in_lines("Uno que no cabe de ninguna manera en dos", board::LETTERS), ["Uno que no cabe", "de ninguna maner…"]);
    assert_eq!(board::in_lines("", board::LETTERS), [""]);
}

#[test]
fn the_window_is_never_lower_than_the_original_nor_too_high() {
    assert_eq!([-9000, 0, 274, 330, 9000].map(board::rows_at), [0, 0, 0, 1, 4]);
}

#[test]
fn going_back_takes_off_what_was_tried_on() {
    let mut look = boy(WORN);
    look.put_on(garment(LookPart::Hat, 1006));
    let mut plugin = LookOrganizer { look, ..LookOrganizer::default() };
    let client = client(LookOrganizer::default());
    plugin.reset();
    assert_eq!(plugin.look, client.me().look);
}

#[test]
fn a_collectible_look_is_worn_whole_and_only_while_nothing_of_it_changes() {
    let own = CollectibleLook { id: "101".into(), look: boy("hd-190-8.ch-3111-73.lg-3116-1320.ha-6052-61") };
    let wears = |look: Look| {
        let plugin = LookOrganizer { collectible: Some(own.clone()), changes: changed(&boy(WORN), &look), look, ..LookOrganizer::default() };
        let mut client = client(LookOrganizer { borrowed: [6052].into(), owned: Some(vec![6052]), ..plugin });
        client.change_user("Me", |me| me.look = boy(WORN));
        client.plugin().save();
        client.did(|| Looks.wear_collectible("101"))
    };
    let mut other = own.look.clone();
    other.put_on(garment(LookPart::Shirt, 220));
    assert_eq!((wears(own.look.clone()), wears(other)), (true, false));
}

#[test]
fn an_effect_is_put_on_when_saving_without_touching_the_look() {
    let mut client = client(LookOrganizer { look: boy(WORN), effect: Some(None), ..LookOrganizer::default() });
    client.change_user("Me", |me| me.look = boy(WORN));
    client.plugin().save();
    assert!(client.did(|| Me.use_effect(None)) && !client.did(|| Me.wear(&boy(WORN))));
}

#[test]
fn the_time_that_is_left_is_said_in_two_units() {
    assert_eq!([90, 7500, 176400].map(extras::time), ["1 min", "2 h 5 min", "2 d 1 h"]);
}

#[test]
fn a_look_is_kept_in_every_place_of_the_wardrobe() {
    let client = client(LookOrganizer { look: boy(WORN), ..LookOrganizer::default() });
    for place in [10, 11, PLACES as u32] {
        client.plugin().tell_kept(place);
    }
    let sent = |place: i32| (place, WORN.to_owned(), "M".to_owned());
    assert!(client.did(|| Looks.save(10, &boy(WORN))));
    assert!(client.did(|| Outgoing::SaveWardrobeOutfit.send(sent(11))) && client.did(|| Outgoing::SaveWardrobeOutfit.send(sent(14))));
    assert!(!client.did(|| Outgoing::SaveWardrobeOutfit.send(sent(10))));
}

#[test]
fn the_favourites_that_go_together_follow_the_order_of_the_groups() {
    let hats = [hat(1, Kind::Nft, true), hat(9, Kind::Normal, true), hat(5, Kind::Rare, true), hat(3, Kind::Nft, true), hat(7, Kind::Rare, false)];
    let together = |first, age| -> Vec<u32> {
        let groups = grouped(&hats, Filter::All, first, age);
        groups[0].1.iter().map(|hat| hat.number).collect()
    };
    assert_eq!(together(First::Bought, Age::Newest), [3, 1, 5, 9]);
    assert_eq!(together(First::Normal, Age::Oldest), [9, 1, 3, 5]);
}

#[test]
fn a_garment_without_colours_does_not_forget_those_of_before() {
    let mut last = LastInks::new();
    for figure in ["ha-1006-61-73", "ha-5866", "ha-1007-92", "ha-5866"] {
        crate::inks::remember(&mut last, &boy(figure));
    }
    let inks = Inks { last: last["ha"].clone(), usual: 1 };
    let bare = boy("ha-5866").garment(LookPart::Hat);
    let colors = |areas| crate::shelf::painted(LookPart::Hat, 1006, areas, bare.as_ref(), &inks).colors;
    assert_eq!((colors(0), colors(1), colors(3)), (vec![], vec![92], vec![92, 73, 1]));
}

#[test]
fn a_garment_never_steps_on_another() {
    let sized = |number, size| Hat { size, ..hat(number, Kind::Rare, false) };
    let taller = [(Group::Rare, (1..=12).map(|number| sized(number, (40, if number == 2 { 80 } else { 40 }))).collect())];
    assert_eq!(Shelf::new(&taller, false, false).seen(0).farthest(), 84);
    let wider = [(Group::Rare, (1..=6).map(|number| sized(number, (if number == 6 { 70 } else { 40 }, 40))).collect())];
    assert_eq!(Shelf::new(&wider, false, false).seen(0).farthest(), 50);
}

#[test]
fn who_installs_it_inside_of_the_hotel_is_told_to_enter_again() {
    let is_told = |plugin: LookOrganizer| {
        let mut client = client(plugin);
        client.happens(Started { is_first: true });
        client.did(|| Notifications.alert("Look organizer", crate::ENTER_AGAIN))
    };
    assert!(is_told(LookOrganizer::default()));
    assert!(!is_told(LookOrganizer { owned: Some(vec![5866]), ..LookOrganizer::default() }));
}

#[test]
fn before_entering_again_the_clothes_of_the_wardrobe_are_known_to_be_yours() {
    let mut client = client(LookOrganizer::default());
    client.command("clothes");
    let mine = |client: &Client<LookOrganizer>| client.plugin().known_to_be_mine().contains(&5866);
    assert!(!mine(&client));
    client.happens(Wardrobe { looks: vec![SavedLook { place: 3, look: boy("hd-180-1.ha-5866-61") }] });
    assert!(mine(&client));
}

#[test]
fn the_shelf_only_shows_whole_rows() {
    let sized = |number| Hat { size: (40, if number == 8 { 80 } else { 40 }), ..hat(number, Kind::Rare, false) };
    let groups = [(Group::Rare, (1..=36).map(sized).collect())];
    let shelf = Shelf::new(&groups, true, false);
    assert_eq!([0, 20, 21, 70, 71, 999].map(|scroll| shelf.row_at(scroll)), [0, 0, 21, 21, 71, 155]);
    assert!(shelf.sees(0, 71) && shelf.sees(155, 200) && shelf.sees(0, 300));
    assert!(!shelf.sees(-21, 50) && !shelf.sees(171, 221), "neither the first one nor the last one can be cut");
    let wheel = |scroll, steps| {
        let (nowhere, held) = (Point::default(), Held::default());
        let gesture = Gesture::Wheel(steps);
        let touch = CanvasTouch { gesture, at: nowhere, from: nowhere, id: None, over: None, path: Vec::new(), held, is_dragging: false, since: nowhere };
        shelf.wish(&touch, scroll, &mut 0)
    };
    assert_eq!([wheel(0, -1), wheel(71, -1), wheel(155, -1), wheel(71, 1), wheel(0, 1)], [21, 155, 155, 21, 0].map(|to| Some(shelf::Wish::Scroll(to))));
}

#[test]
fn a_look_is_only_kept_where_the_club_of_the_player_lets_it() {
    let keeps = |club, place| {
        let mut client = client(LookOrganizer::default());
        client.is_in_the_club(club);
        LookOrganizer::has_place(place)
    };
    assert_eq!([Club::None, Club::Club, Club::Vip].map(|club| (keeps(club, 1), keeps(club, 6))), [(false, false), (true, false), (true, true)]);
}

#[test]
fn a_colour_chosen_without_a_garment_is_for_the_next_one() {
    let mut last = LastInks::from([("ha".to_owned(), vec![61, 73])]);
    crate::inks::choose(&mut last, LookPart::Hat, &[92]);
    let inks = Inks { last: last["ha"].clone(), usual: 1 };
    assert_eq!(crate::shelf::painted(LookPart::Hat, 1006, 2, None, &inks).colors, [92, 73]);
}

#[test]
fn without_the_bar_of_filters_there_is_one_more_row() {
    let groups = [(Group::Rare, (1..=36).map(|number| hat(number, Kind::Rare, false)).collect())];
    let shelf = |height| Shelf::new(&groups, true, false).seen(height);
    assert!(!shelf(shelf::HEIGHT).sees(3 * 50 + shelf::TITLE, 4 * 50 + shelf::TITLE));
    assert!(shelf(shelf::HEIGHT + shelf::LIFT).sees(3 * 50 + shelf::TITLE, 4 * 50 + shelf::TITLE));
    let lift = |has_filters, search: Option<String>| LookOrganizer { has_filters, search, ..LookOrganizer::default() }.lift();
    assert_eq!([lift(false, None), lift(true, None), lift(false, Some(String::new()))], [shelf::LIFT, 0, 0]);
}

#[test]
fn what_is_shown_as_yours_can_be_saved_before_entering_again() {
    let tries = |number| {
        let choices = vec![GarmentChoice { number, colors: 1, needs_club: false, is_sold: true }];
        let (look, borrowed) = (boy(&format!("{WORN}.ha-{number}-61")), [number].into());
        let mut client = client(LookOrganizer { look, borrowed, choices, shows_missing: true, page: HEAD, parts: parts::FIRSTS.to_vec(), ..LookOrganizer::default() });
        client.change_user("Me", |me| me.look = boy(WORN));
        client.happens(Wardrobe { looks: vec![SavedLook { place: 3, look: boy("hd-180-1.ha-5866-61") }] });
        (client.plugin().garments()[0].is_mine, client.plugin().can_save())
    };
    assert_eq!([5866, 6052].map(tries), [(true, true), (false, false)]);
}

#[test]
fn what_needs_the_club_is_not_saved_without_it() {
    let lack = |club, hat: &str, worn: &str| {
        let mut client = client(LookOrganizer { look: boy(&format!("{WORN}.{hat}")), ..LookOrganizer::default() });
        client.change_user("Me", |me| me.look = boy(&format!("{WORN}.{worn}")));
        client.is_in_the_club(club);
        let choice = |number, needs_club| GarmentChoice { number, colors: 1, needs_club, is_sold: false };
        let color = |number, needs_club| GarmentColor { number, color: Color::WHITE, needs_club };
        client.when(|| Looks.garments(LookPart::Hat, Gender::Male), vec![choice(1006, false), choice(1024, true)]);
        client.when(|| Looks.colors(LookPart::Hat), vec![color(61, false), color(1320, true)]);
        client.plugin().lack()
    };
    assert_eq!(lack(Club::None, "ha-1024-61", "ha-1006-61"), Some(Lack::Club), "a garment of the club");
    assert_eq!(lack(Club::None, "ha-1006-1320", "ha-1006-61"), Some(Lack::Club), "a colour of the club");
    assert_eq!(lack(Club::None, "ha-1006-61-1320", "ha-1006-61"), None, "a colour that the garment does not have");
    assert_eq!(lack(Club::None, "ha-1024-61", "ha-1024-61"), None, "what they already wear");
    assert_eq!(lack(Club::Club, "ha-1024-1320", "ha-1006-61"), None);
}

#[test]
fn three_lines_of_looks_fit_in_the_window() {
    assert_eq!([0, 21, 22, 28].map(|looks| extras::fit(looks, shelf::HEIGHT)), [true, true, false, false]);
    assert_eq!([shelf::HEIGHT, shelf::HEIGHT + 4 * shelf::SIDE].map(extras::whole_lines), [192, 390]);
}

#[test]
fn a_garment_that_is_already_worn_does_not_stop_saving() {
    let number = boy(WORN).garments()[0].number;
    let can_save = |outside: &str| {
        let plugin = LookOrganizer { look: boy(WORN), borrowed: [number].into(), owned: Some(vec![]), ..LookOrganizer::default() };
        let mut client = client(plugin);
        client.change_user("Me", |me| me.look = boy(outside));
        client.plugin().can_save()
    };
    assert_eq!([WORN, "hd-99999-1"].map(can_save), [true, false]);
}
