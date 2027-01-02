use plugins::prelude::*;

const ROOM_LOOK_RETRY: Duration = Duration::from_millis(200);
const FIRST_SAVE_WARNING: &str = "Warning: Photos taken with clothes that are not yet for sale and/or that you have not purchased may result in sanctions. Use at your own risk.";

const PAGES: [&[(LookPart, &str)]; 5] = [
    &[(LookPart::Body, "")],
    &[
        (LookPart::Hair, "head_hair"),
        (LookPart::Hat, "head_hats"),
        (LookPart::HeadAccessory, "head_accessories"),
        (LookPart::Glasses, "head_eyewear"),
        (LookPart::FaceAccessory, "head_face_accessories"),
    ],
    &[
        (LookPart::Shirt, "top_shirt"),
        (LookPart::Print, "top_prints"),
        (LookPart::Jacket, "top_jacket"),
        (LookPart::ChestAccessory, "top_accessories"),
    ],
    &[
        (LookPart::Trousers, "bottom_trousers"),
        (LookPart::Shoes, "bottom_shoes"),
        (LookPart::Belt, "bottom_accessories"),
    ],
    &[
        (LookPart::Pet, "icon_misc_pets"),
        (LookPart::Extra, "icon_misc_misc"),
    ],
];

const FIRST_PARTS: [LookPart; 5] = [
    LookPart::Body,
    LookPart::Hair,
    LookPart::Shirt,
    LookPart::Trousers,
    LookPart::Pet,
];
const SHIRT_ICON_OFFSETS: [(i32, i32); 4] = [(0, 0), (-2, 0), (3, 2), (0, -2)];
pub(super) const PAGE_TAB_TITLES: [&str; 5] = [""; 5];
const PAGE_ICONS: [Image; 5] = [
    image!("ae_tabs_generic.png"),
    image!("ae_tabs_head.png"),
    image!("ae_tabs_torso.png"),
    image!("ae_tabs_legs.png"),
    image!("ae_tabs_misc.png"),
];
const FACINGS: [Direction; 8] = [
    Direction::South,
    Direction::SouthWest,
    Direction::West,
    Direction::NorthWest,
    Direction::North,
    Direction::NorthEast,
    Direction::East,
    Direction::SouthEast,
];
const EDITOR: Color = Color::of(0xE9E9E1);
const COLOR_LIST_HEIGHT: u32 = 117;

#[part]
pub struct DeveloperWardrobe {
    #[skip]
    look: Look,
    #[skip]
    last_saved_look: Option<Look>,
    #[skip]
    name: String,
    #[skip]
    #[default(LookPart::Body)]
    part: LookPart,
    #[skip]
    hovered_gender: Option<Gender>,
    #[skip]
    hovered_part: Option<LookPart>,
    #[skip]
    hovered_save: bool,
    #[skip]
    page: usize,
    #[skip]
    facing: usize,
    #[skip]
    original_look: Option<Look>,
    #[skip]
    spoofed_look: Option<Look>,
    #[skip]
    timer: Timer,
    #[skip]
    warned_this_session: bool,
}

pub(super) fn gender_code(gender: Gender) -> &'static str {
    if gender == Gender::Female { "F" } else { "M" }
}

fn simulate_look(look: &Look) -> bool {
    let Some(user) = Me.user() else {
        return false;
    };
    Incoming::UserChange.simulate((
        user.index,
        look.figure.clone(),
        gender_code(look.gender),
        user.motto,
        user.achievement_points as i32,
    ));
    true
}

fn draw_gender(ui: &mut Ui, gender: Gender, hovered: Option<Gender>) -> Option<CanvasTouch> {
    let canvas = ui.canvas(250, 39, |draw| {
        draw.layer((gender, hovered), |draw| {
            for (index, (choice, name)) in [(Gender::Male, "Male"), (Gender::Female, "Female")]
                .into_iter()
                .enumerate()
            {
                let x = 8 + index as i32 * 116;
                let id = 60 + index as u32;
                let state = if choice == gender || Some(choice) == hovered {
                    ""
                } else {
                    "_off"
                };
                draw.rect((x, 0), (94, 36)).opacity(0).id(id);
                draw.client_image(
                    format!("avatar_editor_tabs_gender_{}{state}", name.to_lowercase()),
                    (x, 0),
                );
                draw.text(Hotel.translate(name), (x + 46, 11))
                    .size(14)
                    .bold()
                    .color(Color::of(0x222222))
                    .id(id);
            }
        });
    });
    #[cfg(test)]
    let canvas = canvas.tip("Choose avatar sex");
    canvas.follow_pointer().touched()
}

fn draw_part_selector(
    ui: &mut Ui,
    page: usize,
    selected: LookPart,
    hovered: Option<LookPart>,
) -> Option<CanvasTouch> {
    if page == 0 {
        return None;
    }

    ui.canvas(280, 39, |draw| {
        draw.layer((page, selected, hovered), |draw| {
            for (index, (part, icon)) in PAGES[page].iter().enumerate() {
                let x = 6 + index as i32 * 52;
                let Some(part_index) = LookPart::ALL.iter().position(|known| known == part) else {
                    continue;
                };
                let id = part_index as u32 + 1;
                let state = if *part == selected || Some(*part) == hovered {
                    ""
                } else {
                    "_off"
                };
                let (x_offset, y_offset) = if page == 2 {
                    SHIRT_ICON_OFFSETS[index]
                } else {
                    (0, 0)
                };
                draw.client_image(
                    format!("avatar_editor_tabs_{icon}{state}"),
                    (x + x_offset, y_offset),
                );
                draw.rect((x, 0), (47, 35)).opacity(0).id(id);
            }
        });
    })
    .follow_pointer()
    .touched()
}

fn draw_rotate(ui: &mut Ui) -> bool {
    ui.canvas(136, 30, |draw| {
        draw.client_image("avatar_editor_rotate_avatar_button", (45, 0));
        draw.rect((45, 0), (46, 30)).opacity(0).id(1);
    })
    .touched()
    .is_some_and(|touch| touch.clicked() == Some(1))
}

fn draw_save(ui: &mut Ui, hovered: bool) -> Option<CanvasTouch> {
    let canvas = ui.canvas(136, 30, |draw| {
        draw.layer(hovered, |draw| {
            draw.rect((0, 0), (136, 30)).color(Color::BLACK).round(4);
            draw.rect((2, 2), (132, 26))
                .color(if hovered {
                    Color::of(0xEBEBEB)
                } else {
                    Color::of(0xD9D9D9)
                })
                .round(2);
            draw.text(Hotel.translate("Save changes"), (68, 15))
                .size(14)
                .bold()
                .centred()
                .color(Color::BLACK)
                .id(1);
            draw.rect((0, 0), (136, 30)).opacity(0).id(1);
        });
    });
    #[cfg(test)]
    let canvas = canvas.tip("Save changes");
    canvas.follow_pointer().touched()
}

fn set_color_area(look: &mut Look, part: LookPart, area: usize, number: u32, default: u32) {
    if let Some(mut garment) = look.garment(part) {
        garment.colors.resize(2, default);
        garment.colors[area] = number;
        look.put_on(garment);
    }
}

fn draw_color_area(
    ui: &mut Ui,
    part: LookPart,
    look: &mut Look,
    one_color_choice: &GarmentChoice,
    default_color: u32,
    area: usize,
) {
    let mut palette_look = look.clone();
    if let Some(mut garment) = palette_look.garment(part) {
        garment.number = one_color_choice.number;
        garment.colors = vec![
            look.garment(part)
                .and_then(|worn| worn.colors.get(area).copied())
                .unwrap_or(default_color),
        ];
        palette_look.put_on(garment);
    }

    let changed = ui
        .garment_colors(part, &mut palette_look)
        .height(COLOR_LIST_HEIGHT)
        .scrollbar(Scrollbar::classic())
        .changed();
    if changed
        && let Some(color) = palette_look
            .garment(part)
            .and_then(|garment| garment.colors.first().copied())
    {
        set_color_area(look, part, area, color, default_color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn devwar_preserves_the_other_color_area() {
        let mut look = Look::new("ch-210-1-2", Gender::Male);
        set_color_area(&mut look, LookPart::Shirt, 0, 10, 1);
        set_color_area(&mut look, LookPart::Shirt, 1, 20, 1);
        assert_eq!(look.figure, "ch-210-10-20");
    }

    #[test]
    fn devwar_pages_start_with_their_first_subcategory() {
        for (page, parts) in PAGES.iter().enumerate() {
            assert_eq!(FIRST_PARTS[page], parts[0].0);
        }
    }
}

fn draw_clothes(ui: &mut Ui, part: LookPart, look: &mut Look) {
    ui.garments(part, look)
        .height(200)
        .scrollbar(Scrollbar::classic());
    ui.space(8);

    let Some(garment) = look.garment(part) else {
        ui.garment_colors(part, look)
            .height(COLOR_LIST_HEIGHT)
            .scrollbar(Scrollbar::classic());
        return;
    };
    let choices = Looks.garments(part, look.gender);
    let areas = choices
        .iter()
        .find(|choice| choice.number == garment.number)
        .map_or(garment.colors.len(), |choice| choice.colors as usize);
    if areas != 2 {
        ui.garment_colors(part, look)
            .height(COLOR_LIST_HEIGHT)
            .scrollbar(Scrollbar::classic());
        return;
    }
    let Some(one_color_choice) = choices.iter().find(|choice| choice.colors == 1) else {
        ui.garment_colors(part, look)
            .height(COLOR_LIST_HEIGHT)
            .scrollbar(Scrollbar::classic());
        return;
    };
    let mut colors = Looks.colors(part);
    colors.sort_by_key(|color| color.needs_club);
    let Some(default_color) = colors.first().map(|color| color.number) else {
        ui.garment_colors(part, look)
            .height(COLOR_LIST_HEIGHT)
            .scrollbar(Scrollbar::classic());
        return;
    };

    ui.grid(2, |ui| {
        draw_color_area(ui, part, look, one_color_choice, default_color, 0);
        draw_color_area(ui, part, look, one_color_choice, default_color, 1);
    });
}

impl DeveloperWardrobe {
    pub(super) fn spoofing(&self) -> bool {
        self.spoofed_look.is_some()
    }

    pub(super) fn draw(&mut self, ui: &mut Ui, header_color: Option<Color>) -> Option<Look> {
        let mut save = false;
        let header = ui.header(self.name.clone(), |_| {});
        if let Some(color) = header_color {
            header.color(color);
        }
        ui.tab_style(
            Style::new()
                .color(Color::of(0xC5_CC_C1))
                .opacity(50)
                .round_each([8, 8, 0, 0])
                .border(Color::of(0x777777), 1)
                .hovered(|style| style.opacity(100))
                .chosen(|style| {
                    style
                        .color(EDITOR)
                        .opacity(100)
                        .round_each([8, 8, 0, 0])
                        .border(EDITOR, 0)
                }),
        );

        for (page, (title, icon)) in PAGE_TAB_TITLES.iter().zip(PAGE_ICONS).enumerate() {
            ui.tab(*title, |ui| {
                if self.page != page {
                    self.page = page;
                    self.part = FIRST_PARTS[page];
                    self.hovered_gender = None;
                    self.hovered_part = None;
                    self.hovered_save = false;
                }

                ui.row(|ui| {
                    ui.boxed(|ui| {
                        ui.space(8);
                        if self.page == 0
                            && let Some(touch) =
                                draw_gender(ui, self.look.gender, self.hovered_gender)
                        {
                            match touch.gesture {
                                Gesture::Hovered => {
                                    self.hovered_gender = match touch.over {
                                        Some(60) => Some(Gender::Male),
                                        Some(61) => Some(Gender::Female),
                                        _ => None,
                                    };
                                }
                                Gesture::Left => self.hovered_gender = None,
                                _ => {}
                            }
                            if let Some(id) = touch.clicked() {
                                self.look.gender = match id {
                                    60 => Gender::Male,
                                    61 => Gender::Female,
                                    _ => self.look.gender,
                                };
                            }
                        }

                        if let Some(touch) =
                            draw_part_selector(ui, self.page, self.part, self.hovered_part)
                        {
                            match touch.gesture {
                                Gesture::Hovered => {
                                    self.hovered_part = touch.over.and_then(|id| {
                                        id.checked_sub(1)
                                            .and_then(|index| LookPart::ALL.get(index as usize))
                                            .copied()
                                    });
                                }
                                Gesture::Left => self.hovered_part = None,
                                _ => {}
                            }
                            if let Some(part) = touch
                                .clicked()
                                .and_then(|id| id.checked_sub(1))
                                .and_then(|index| LookPart::ALL.get(index as usize))
                            {
                                self.part = *part;
                            }
                        }

                        draw_clothes(ui, self.part, &mut self.look);
                    })
                    .color(EDITOR)
                    .width(332)
                    .height(380)
                    .padding(0);

                    ui.boxed(|ui| {
                        ui.row(|ui| {
                            ui.boxed(|_| {}).color(EDITOR).padding(0);
                            ui.boxed(|ui| {
                                ui.space(40);
                                ui.avatar(&self.look)
                                    .large()
                                    .facing(FACINGS[self.facing])
                                    .centred();
                                if draw_rotate(ui) {
                                    self.facing = (self.facing + 1) % FACINGS.len();
                                }
                                ui.space(50);
                                if let Some(touch) = draw_save(ui, self.hovered_save) {
                                    match touch.gesture {
                                        Gesture::Hovered => {
                                            self.hovered_save = touch.over == Some(1);
                                        }
                                        Gesture::Left => self.hovered_save = false,
                                        _ => {}
                                    }
                                    save = touch.clicked() == Some(1);
                                }
                            })
                            .color(EDITOR)
                            .width(136)
                            .height(380)
                            .padding(0);
                        });
                    })
                    .color(EDITOR)
                    .height(380)
                    .padding(0);
                });
            })
            .icon(icon);
        }

        save.then(|| self.look.clone())
    }

    pub(super) fn open_editor(&mut self) {
        let me = Me.about();
        self.name = me
            .as_ref()
            .map_or_else(|| Hotel.translate("Avatar"), |me| me.name.clone());
        if let Some(user) = Users.selected() {
            self.look = user.look;
            self.name = user.name;
        } else if let Some(look) = &self.last_saved_look {
            self.look = look.clone();
        } else if let Some(me) = me {
            self.look = me.look;
        } else {
            self.look = Look::default();
        }
        self.part = LookPart::Body;
        self.page = 0;
        self.hovered_part = None;
        self.facing = 0;
    }

    pub(super) fn start_spoof(&mut self, look: Look) {
        self.last_saved_look = Some(look.clone());
        if self.original_look.is_none() {
            let Some(me) = Me.about() else {
                return;
            };
            self.original_look = Some(me.look);
        }
        if !self.warned_this_session {
            Notifications.alert(
                Hotel.translate("Developer Wardrobe"),
                Hotel.translate(FIRST_SAVE_WARNING),
            );
            self.warned_this_session = true;
        }
        self.spoofed_look = Some(look);
        if let Some(look) = &self.spoofed_look
            && !simulate_look(look)
        {
            self.schedule_spoof_retry();
        }
    }

    pub(super) fn reapply_spoof(&mut self) {
        self.timer.stop();
        if self.spoofed_look.is_some() {
            self.schedule_spoof_retry();
        }
    }

    fn retry_spoof(&mut self) {
        let Some(look) = self.spoofed_look.clone() else {
            self.timer.stop();
            return;
        };
        if !simulate_look(&look) {
            self.schedule_spoof_retry();
        } else {
            self.timer.stop();
        }
    }

    fn schedule_spoof_retry(&mut self) {
        self.timer.automate(ROOM_LOOK_RETRY, Self::retry_spoof);
    }

    pub(super) fn stop_spoof(&mut self, restore: bool) {
        self.timer.stop();
        let original = self.original_look.take();
        self.spoofed_look = None;
        if restore && let Some(look) = original {
            simulate_look(&look);
        }
    }
}
