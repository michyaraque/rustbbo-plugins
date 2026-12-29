use plugins::prelude::*;

pub fn domain_end(hotel: HotelName) -> &'static str {
    match hotel {
        HotelName::Nl => "nl",
        HotelName::De => "de",
        HotelName::Fr => "fr",
        HotelName::It => "it",
        HotelName::Es => "es",
        HotelName::Fi => "fi",
        HotelName::ComBr => "com.br",
        HotelName::ComTr => "com.tr",
        _ => "com",
    }
}

pub fn imager_of(hotel: Option<HotelName>) -> String {
    format!("https://www.habbo.{}/habbo-imaging/avatarimage", domain_end(hotel.unwrap_or(HotelName::Com)))
}

pub fn head_of(imager: &str, look: &Look) -> Option<String> {
    let figure_is_safe = !look.figure.is_empty() && look.figure.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.');
    if !figure_is_safe {
        return None;
    }
    let gender = if look.gender == Gender::Female { "F" } else { "M" };
    let joiner = if imager.contains('?') { '&' } else { '?' };
    Some(format!("{imager}{joiner}figure={}&gender={gender}&headonly=1&direction=2&head_direction=2&gesture=sml&size=m", look.figure))
}
