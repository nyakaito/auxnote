//! Full-page library grids: albums, artists, podcasts, episodes.

use crate::api::models::{join_names, pick_image};
use crate::app::App;
use crate::i18n::gettext;
use crate::model::{Action, Page};
use crate::theme::{self, Icon};

use super::widgets;

pub fn show(app: &mut App, ui: &mut egui::Ui, page: Page) {
    let palette = app.palette;
    ui.add_space(8.0);
    let locale = app.locale;
    theme::text(
        ui,
        gettext(locale, "Your Library"),
        theme::bold(30.0),
        palette.text,
    );
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        for (target, label) in [
            (Page::Albums, gettext(locale, "Albums")),
            (Page::Library, gettext(locale, "Playlists")),
            (Page::Artists, gettext(locale, "Artists")),
            (Page::Podcasts, gettext(locale, "Podcasts")),
            (Page::Episodes, gettext(locale, "Episodes")),
            (Page::LikedSongs, gettext(locale, "Liked Songs")),
        ] {
            if theme::soft_button(ui, &palette, None, &label, target == page).clicked()
                && target != page
            {
                app.actions.push(Action::Open(target));
            }
        }
        if theme::soft_button(
            ui,
            &palette,
            Some(Icon::PanelLeft),
            &gettext(locale, "Quick switcher"),
            app.settings.sidebar_visible,
        )
        .clicked()
        {
            app.actions.push(Action::ToggleSidebar);
        }
    });
    ui.add_space(16.0);
    bookmarks(app, ui);
    if page == Page::Library {
        playlists(app, ui);
        return;
    }
    let (title, empty_title, empty_body) = match page {
        Page::Albums => (
            gettext(locale, "Albums"),
            gettext(locale, "No saved albums"),
            gettext(locale, "Saved albums appear here."),
        ),
        Page::Artists => (
            gettext(locale, "Artists"),
            gettext(locale, "No followed artists"),
            gettext(locale, "Followed artists appear here."),
        ),
        Page::Podcasts => (
            gettext(locale, "Podcasts"),
            gettext(locale, "No podcasts yet"),
            gettext(locale, "Followed podcasts appear here."),
        ),
        _ => (
            gettext(locale, "Episodes"),
            gettext(locale, "No saved episodes"),
            gettext(locale, "Saved episodes appear here."),
        ),
    };
    theme::section_title(ui, &palette, title.as_ref());
    ui.add_space(10.0);
    match page {
        Page::Albums => {
            let card_height = widgets::card_row_height(ui);
            let count = app.library.albums.items.len();
            widgets::virtual_wrapped_cards(ui, count, card_height, |ui, index| {
                let album = app.library.albums.items[index].album.clone();
                let id = album.id.clone();
                let uri = album.uri.clone();
                let subtitle = join_names(album.artists.iter().map(|artist| artist.name.as_str()));
                let context_here = app.playing_context_uri().as_deref() == Some(uri.as_str());
                let playing_here = context_here && app.believed_playing();
                let card_art = app.art_px(widgets::CARD_ART);
                let card = widgets::card(
                    ui,
                    app,
                    pick_image(&album.images, card_art),
                    &album.name,
                    &subtitle,
                    widgets::CardCover::square(playing_here),
                );
                if card.play {
                    if context_here {
                        app.actions.push(Action::TogglePlay);
                    } else {
                        app.actions.push(Action::PlayContext {
                            uri,
                            offset_uri: None,
                            offset_index: None,
                        });
                    }
                }
                if card.clicked {
                    app.actions.push(Action::Open(Page::Album(id)));
                }
                egui::Popup::context_menu(&card.response)
                    .id(ui.make_persistent_id(("library-album-menu", &album.uri)))
                    .frame(widgets::menu_frame(&palette))
                    .show(|ui| widgets::context_menu_items(ui, app, &album.uri, &album.name, None));
            });
            let list = &app.library.albums;
            let (loading, error, can_load, empty) = (
                list.loading,
                list.error.clone(),
                list.can_load_more(),
                list.items.is_empty() && list.loaded_once,
            );
            footer(
                app,
                ui,
                page,
                loading,
                error,
                can_load,
                empty,
                &empty_title,
                &empty_body,
                Icon::Disc,
            );
        }
        Page::Artists => {
            let card_height = widgets::card_row_height(ui);
            let count = app.library.artists.items.len();
            let artist_label = gettext(locale, "Artist");
            widgets::virtual_wrapped_cards(ui, count, card_height, |ui, index| {
                let artist = app.library.artists.items[index].clone();
                let id = artist.id.clone();
                let uri = artist.uri.clone();
                let context_here = app.playing_context_uri().as_deref() == Some(uri.as_str());
                let playing_here = context_here && app.believed_playing();
                let card_art = app.art_px(widgets::CARD_ART);
                let card = widgets::card(
                    ui,
                    app,
                    pick_image(&artist.images, card_art),
                    &artist.name,
                    &artist_label,
                    widgets::CardCover::portrait(playing_here),
                );
                if card.play {
                    if context_here {
                        app.actions.push(Action::TogglePlay);
                    } else {
                        app.actions.push(Action::PlayContext {
                            uri,
                            offset_uri: None,
                            offset_index: None,
                        });
                    }
                }
                if card.clicked {
                    app.actions.push(Action::Open(Page::Artist(id)));
                }
                egui::Popup::context_menu(&card.response)
                    .id(ui.make_persistent_id(("library-artist-menu", &artist.uri)))
                    .frame(widgets::menu_frame(&palette))
                    .show(|ui| {
                        widgets::context_menu_items(ui, app, &artist.uri, &artist.name, None)
                    });
            });
            let list = &app.library.artists;
            let (loading, error, can_load, empty) = (
                list.loading,
                list.error.clone(),
                list.can_load_more(),
                list.items.is_empty() && list.loaded_once,
            );
            footer(
                app,
                ui,
                page,
                loading,
                error,
                can_load,
                empty,
                &empty_title,
                &empty_body,
                Icon::Users,
            );
        }
        Page::Podcasts => {
            let card_height = widgets::card_row_height(ui);
            let count = app.library.shows.items.len();
            widgets::virtual_wrapped_cards(ui, count, card_height, |ui, index| {
                let show = app.library.shows.items[index].show.clone();
                let id = show.id.clone();
                let card_art = app.art_px(widgets::CARD_ART);
                let card = widgets::card(
                    ui,
                    app,
                    pick_image(&show.images, card_art),
                    &show.name,
                    &show.publisher,
                    widgets::CardCover::default(),
                );
                if card.clicked {
                    app.actions.push(Action::Open(Page::Show(id)));
                }
                egui::Popup::context_menu(&card.response)
                    .id(ui.make_persistent_id(("library-show-menu", &show.uri)))
                    .frame(widgets::menu_frame(&palette))
                    .show(|ui| widgets::context_menu_items(ui, app, &show.uri, &show.name, None));
            });
            let list = &app.library.shows;
            let (loading, error, can_load, empty) = (
                list.loading,
                list.error.clone(),
                list.can_load_more(),
                list.items.is_empty() && list.loaded_once,
            );
            footer(
                app,
                ui,
                page,
                loading,
                error,
                can_load,
                empty,
                &empty_title,
                &empty_body,
                Icon::Mic,
            );
        }
        _ => {
            let episodes: Vec<_> = app
                .library
                .episodes
                .items
                .iter()
                .map(|saved| saved.episode.clone())
                .collect();
            widgets::virtual_rows(
                ui,
                episodes.len(),
                super::show::EPISODE_ROW_HEIGHT,
                |ui, index| {
                    super::show::episode_row(app, ui, &episodes[index], None);
                },
            );
            let list = &app.library.episodes;
            let (loading, error, can_load, empty) = (
                list.loading,
                list.error.clone(),
                list.can_load_more(),
                list.items.is_empty() && list.loaded_once,
            );
            footer(
                app,
                ui,
                page,
                loading,
                error,
                can_load,
                empty,
                &empty_title,
                &empty_body,
                Icon::Bookmark,
            );
        }
    }
}

fn bookmarks(app: &mut App, ui: &mut egui::Ui) {
    let locale = app.locale;
    let palette = app.palette;
    egui::CollapsingHeader::new(gettext(locale, "Local bookmarks"))
        .id_salt("auxnote-local-bookmarks")
        .show(ui, |ui| {
            if app.bookmarks.is_empty() {
                theme::subtle(ui, &palette, &gettext(locale, "Bookmark a track or album from its menu."));
            }
            for bookmark in &app.bookmarks {
                ui.push_id(&bookmark.uri, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if theme::link(ui, &bookmark.title, theme::medium(14.0), palette.text).clicked() {
                            app.actions.push(Action::OpenLink(bookmark.uri.clone()));
                        }
                        if theme::icon_button(
                            ui, Icon::X, 14.0, palette.secondary, palette.text,
                            &gettext(locale, "Remove local bookmark"),
                        ).clicked() {
                            app.actions.push(Action::ToggleBookmark(bookmark.clone()));
                        }
                    });
                });
            }
        });
    ui.add_space(8.0);
}

fn playlists(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let locale = app.locale;
    theme::section_title(ui, &palette, &gettext(locale, "Playlists"));
    ui.add_space(10.0);
    let count = match &app.library.playlists {
        crate::model::Loadable::Loaded(items) if !items.is_empty() => items.len(),
        crate::model::Loadable::Loaded(_) => {
            widgets::empty_state(
                ui,
                &palette,
                Icon::Music,
                &gettext(locale, "No playlists yet"),
                &gettext(locale, "Your saved and created playlists appear here."),
            );
            return;
        }
        crate::model::Loadable::Failed(error) => {
            let error = error.clone();
            widgets::error_row(ui, app, &error, Some(Page::Library));
            return;
        }
        _ => {
            widgets::loading_row(ui, &palette, locale);
            return;
        }
    };
    let row_height = widgets::card_row_height(ui);
    widgets::virtual_wrapped_cards(ui, count, row_height, |ui, index| {
        let Some(playlist) = app
            .library
            .playlists
            .get()
            .and_then(|items| items.get(index))
            .cloned()
        else {
            return;
        };
        let context_here = app.playing_context_uri().as_deref() == Some(playlist.uri.as_str());
        let card = widgets::card(
            ui,
            app,
            pick_image(&playlist.images, app.art_px(widgets::CARD_ART)),
            &playlist.name,
            playlist.owner_name(),
            widgets::CardCover::square(context_here && app.believed_playing()),
        );
        if card.play {
            app.actions.push(if context_here {
                Action::TogglePlay
            } else {
                Action::PlayContext {
                    uri: playlist.uri.clone(),
                    offset_uri: None,
                    offset_index: None,
                }
            });
        } else if card.clicked {
            app.actions
                .push(Action::Open(Page::Playlist(playlist.id.clone())));
        }
        egui::Popup::context_menu(&card.response)
            .id(ui.make_persistent_id(("library-playlist-menu", &playlist.uri)))
            .frame(widgets::menu_frame(&palette))
            .show(|ui| {
                let owned = app.user_id().is_some_and(|id| playlist.owned_by(id));
                widgets::context_menu_items(
                    ui,
                    app,
                    &playlist.uri,
                    &playlist.name,
                    owned.then_some(&playlist),
                );
            });
    });
}

#[allow(clippy::too_many_arguments)]
fn footer(
    app: &mut App,
    ui: &mut egui::Ui,
    page: Page,
    loading: bool,
    error: Option<String>,
    can_load: bool,
    empty: bool,
    empty_title: &str,
    empty_body: &str,
    icon: Icon,
) {
    let palette = app.palette;
    if !app.network_reachable && empty {
        widgets::empty_state(
            ui,
            &palette,
            Icon::WifiOff,
            &gettext(app.locale, "You're offline"),
            &gettext(
                app.locale,
                "Spotifast will reconnect automatically when your connection returns.",
            ),
        );
        return;
    }
    if loading {
        ui.add_space(8.0);
        widgets::loading_row(ui, &palette, app.locale);
    }
    if let Some(error) = error {
        widgets::error_row(ui, app, &error, Some(page.clone()));
    }
    if empty && !loading {
        widgets::empty_state(ui, &palette, icon, empty_title, empty_body);
    }
    widgets::load_more_when_near_end(ui, app, page, can_load && !loading);
}
