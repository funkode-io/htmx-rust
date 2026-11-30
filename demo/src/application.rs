//! The application: the catalogs and the use cases on them. Nothing here knows
//! of HTTP, of URLs or of HTML.

use std::sync::Arc;

use tokio::sync::Mutex;

pub const TAGS: [&str; 4] = ["tea", "coffee", "hot", "iced"];

#[derive(Clone)]
pub struct Catalog {
    pub id: u32,
    pub name: String,
    pub tags: Vec<&'static str>,
    pub items: Vec<&'static str>,
}

pub struct Item {
    pub name: &'static str,
    pub catalog_name: String,
}

struct Catalogs {
    how_many_were_ever_started: u32,
    catalogs: Vec<Catalog>,
}

impl Default for Catalogs {
    fn default() -> Self {
        let catalogs_the_demo_starts_with = [
            ("Spring teas", ["tea", "hot"], ["Sencha", "Darjeeling"]),
            (
                "Summer teas",
                ["tea", "iced"],
                ["Iced oolong", "Cold brew green"],
            ),
            (
                "Autumn coffees",
                ["coffee", "iced"],
                ["Cold brew", "Iced latte"],
            ),
            (
                "Winter coffees",
                ["coffee", "hot"],
                ["Espresso", "Flat white"],
            ),
        ];
        Self {
            how_many_were_ever_started: catalogs_the_demo_starts_with.len() as u32,
            catalogs: (1..)
                .zip(catalogs_the_demo_starts_with)
                .map(|(id, (name, tags, items))| Catalog {
                    id,
                    name: name.into(),
                    tags: tags.into(),
                    items: items.into(),
                })
                .collect(),
        }
    }
}

#[derive(Clone, Default)]
pub struct Application(Arc<Mutex<Catalogs>>);

impl Application {
    pub async fn catalogs_named_like_and_tagged_with_all(
        &self,
        name_part: &str,
        tags: &[String],
    ) -> Vec<Catalog> {
        let name_part = name_part.to_lowercase();
        let has_every_tag =
            |catalog: &Catalog| tags.iter().all(|tag| catalog.tags.contains(&tag.as_str()));
        let catalogs = &self.0.lock().await.catalogs;
        catalogs
            .iter()
            .filter(|catalog| catalog.name.to_lowercase().contains(&name_part))
            .filter(|catalog| has_every_tag(catalog))
            .cloned()
            .collect()
    }

    pub async fn catalog(&self, id: u32) -> Option<Catalog> {
        let catalogs = &self.0.lock().await.catalogs;
        catalogs.iter().find(|catalog| catalog.id == id).cloned()
    }

    pub async fn item(&self, catalog_id: u32, item_name: &str) -> Option<Item> {
        let catalog = self.catalog(catalog_id).await?;
        let name = catalog.items.into_iter().find(|&item| item == item_name)?;
        Some(Item {
            name,
            catalog_name: catalog.name,
        })
    }

    pub async fn start_catalog(&self) -> Catalog {
        let mut catalogs = self.0.lock().await;
        catalogs.how_many_were_ever_started += 1;
        let id = catalogs.how_many_were_ever_started;
        let started = Catalog {
            id,
            name: format!("Catalog {id}"),
            tags: Vec::new(),
            items: Vec::new(),
        };
        catalogs.catalogs.push(started.clone());
        started
    }

    pub async fn remove_catalog(&self, id: u32) {
        let mut catalogs = self.0.lock().await;
        catalogs.catalogs.retain(|catalog| catalog.id != id);
    }
}
