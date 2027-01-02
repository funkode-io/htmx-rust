use maud::{DOCTYPE, Markup, PreEscaped, html};

pub fn document(title: &str, drawn_in_its_header: Markup, drawn_in_its_main: Markup) -> Markup {
    html! {
        (DOCTYPE)
        html lang="en" {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                title { (title) }
                style { (PreEscaped(include_str!("layout.css"))) }
            }
            body {
                header { (drawn_in_its_header) }
                main { (drawn_in_its_main) }
            }
        }
    }
}
