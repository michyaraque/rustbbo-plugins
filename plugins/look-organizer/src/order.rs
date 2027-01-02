use plugins::prelude::*;

use crate::catalog::{Group, Kind};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Choice)]
pub enum First {
    #[default]
    Bought,
    Club,
    Normal,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Choice)]
pub enum Age {
    #[default]
    Newest,
    Oldest,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Filter {
    #[default]
    All,
    Favourites,
    Only(Group),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Hat {
    pub number: u32,
    pub areas: u32,
    pub kind: Kind,
    pub is_favourite: bool,
    pub is_mine: bool,
    pub size: (i32, i32),
}

const BOUGHT: [Group; 3] = [Group::Nft, Group::Rare, Group::Redeemed];

impl First {
    fn groups(self) -> Vec<Group> {
        match self {
            First::Bought => [&BOUGHT[..], &[Group::Club, Group::Normal]].concat(),
            First::Club => [&[Group::Club, Group::Normal][..], &BOUGHT].concat(),
            First::Normal => [&[Group::Normal, Group::Club][..], &BOUGHT].concat(),
        }
    }
}

pub fn grouped(hats: &[Hat], filter: Filter, first: First, age: Age) -> Vec<(Group, Vec<Hat>)> {
    let is_seen = |hat: &&Hat| match filter {
        Filter::All => true,
        Filter::Favourites => hat.is_favourite,
        Filter::Only(group) => hat.kind.group() == group,
    };
    let place = |hat: &Hat| match hat.kind.group() {
        _ if !hat.is_mine => Group::Missing,
        _ if filter == Filter::All && hat.is_favourite => Group::Favourite,
        group => group,
    };
    let order = first.groups();
    let of = |group: Group| {
        let mut found: Vec<Hat> = hats.iter().filter(is_seen).filter(|hat| place(hat) == group).cloned().collect();
        let turn = |hat: &Hat| order.iter().position(|one| group == Group::Favourite && *one == hat.kind.group());
        found.sort_by_key(|hat| (!hat.is_favourite, turn(hat), if age == Age::Newest { u32::MAX - hat.number } else { hat.number }));
        (group, found)
    };
    let groups = [&[Group::Favourite][..], &order, &[Group::Missing]].concat();
    groups.into_iter().map(of).filter(|(_, found)| !found.is_empty()).collect()
}
