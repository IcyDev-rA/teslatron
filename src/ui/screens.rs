use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlCanvasElement};

use crate::config::{
    get_rank_tier, next_rank_tier, Difficulty, Direction, FaceConfig, PowerUpType, SuitColor,
    CLASSIC_LEGENDS, FACE_COUNT, GAME_HEIGHT, GAME_WIDTH, MAX_BOMBS, RANK_TIERS, SUIT_PRESETS,
    VISOR_PRESETS,
};
use crate::custom::QUICK_TAUNTS;
use crate::game::Game;
use crate::input::{format_gamepad_button, format_key_code};
use crate::maps::MapId;
use crate::renderer::ArenaRenderer;

use super::dom::{draw_canvas_centered, draw_canvas_fit, escape_html};
use super::state::{LabDraft, RebindTarget, RosterItemDom};
use super::App;

struct HofEntry {
    name: String,
    rating: i32,
    wins: u32,
    kos: u32,
    suit_hex: String,
    face: FaceConfig,
    is_you: bool,
}

fn hof_pos_class(pos: usize) -> &'static str {
    match pos {
        1 => "title-hof-pos gold",
        2 => "title-hof-pos silver",
        3 => "title-hof-pos bronze",
        _ => "title-hof-pos",
    }
}

fn format_p1_move_keys(b: &crate::input::ControlBindings) -> String {
    if b.p1.up == "ArrowUp"
        && b.p1.down == "ArrowDown"
        && b.p1.left == "ArrowLeft"
        && b.p1.right == "ArrowRight"
    {
        "Arrows / WASD".to_string()
    } else {
        format!(
            "{}/{}/{}/{}",
            format_key_code(&b.p1.up),
            format_key_code(&b.p1.down),
            format_key_code(&b.p1.left),
            format_key_code(&b.p1.right),
        )
    }
}

impl App {
    fn ranked_hof_entries(&self) -> Vec<HofEntry> {
        let mut rows: Vec<HofEntry> = CLASSIC_LEGENDS
            .iter()
            .map(|l| HofEntry {
                name: l.name.to_string(),
                rating: l.rating,
                wins: l.wins,
                kos: l.kos,
                suit_hex: l.suit_hex.to_string(),
                face: FaceConfig {
                    top: l.face.0,
                    mid: l.face.1,
                    bot: l.face.2,
                },
                is_you: false,
            })
            .collect();
        rows.push(HofEntry {
            name: self.profile.name.clone(),
            rating: self.profile.stats.rating,
            wins: self.profile.stats.wins,
            kos: self.profile.stats.eliminations,
            suit_hex: self.profile.suit_hex.clone(),
            face: self.profile.face,
            is_you: true,
        });
        rows.sort_by(|a, b| b.rating.cmp(&a.rating).then(b.wins.cmp(&a.wins)));
        rows
    }

    // -------------------------------------------------------------------------
    // SCREEN 1: AUTHENTIC 2000s JAVA APPLET TITLE SCREEN
    // -------------------------------------------------------------------------
    pub(super) fn render_title_screen(&mut self, body: &Element) {
        let suit = self.profile.suit_color();
        self.atlas.ensure_robot_set(&self.doc, &suit);
        let rating = self.profile.stats.rating;
        let wins = self.profile.stats.wins;
        let kos = self.profile.stats.eliminations;
        let tier = get_rank_tier(rating);
        let next_tier = next_rank_tier(rating);
        let dark_bg = suit.shaded_bg(0.62);
        let pad_count = self.input.connected_pads.len();
        let pad_hint = if pad_count > 0 {
            format!(" · {pad_count} Gamepad{} Ready", if pad_count == 1 { "" } else { "s" })
        } else {
            String::new()
        };
        let b = &self.profile.controls;
        let controls_summary = format!(
            "{}: Move | {}: Bomb | {}: Chat | {}: Pause{pad_hint}",
            format_p1_move_keys(b),
            format_key_code(&b.p1.bomb),
            format_key_code(&b.chat),
            format_key_code(&b.pause),
        );

        let hof_rows = self.ranked_hof_entries();
        let mut hof_rows_html = String::new();
        let mut your_pos = hof_rows.len();
        for (idx, r) in hof_rows.iter().enumerate() {
            let pos = idx + 1;
            if r.is_you {
                your_pos = pos;
            }
            let r_tier = get_rank_tier(r.rating);
            let row_cls = if r.is_you { "title-hof-row you" } else { "title-hof-row" };
            let pos_cls = hof_pos_class(pos);
            let you_tag = if r.is_you {
                r#" <span class="title-hof-you-tag">YOU</span>"#
            } else {
                ""
            };
            hof_rows_html.push_str(&format!(
                r##"<div class="{row_cls}" title="{rank} · {wins}W">
                  <span class="{pos_cls}">#{pos}</span>
                  <span class="hof-suit-pip" style="background:{hex};"></span>
                  <span class="title-hof-name">{name}{you_tag}</span>
                  <span class="title-hof-tier-dot" style="background:{rcol};" title="{rank}"></span>
                  <span class="title-hof-pts">{pts}</span>
                </div>"##,
                row_cls = row_cls,
                pos_cls = pos_cls,
                pos = pos,
                hex = escape_html(&r.suit_hex),
                name = escape_html(&r.name),
                you_tag = you_tag,
                rcol = r_tier.color,
                rank = escape_html(r_tier.title),
                wins = r.wins,
                pts = r.rating,
            ));
        }

        let (progress_lbl, progress_pct) = if let Some(next) = next_tier {
            let span = (next.min_rating - tier.min_rating).max(1);
            let pct = (((rating - tier.min_rating) * 100) / span).clamp(0, 100);
            (
                format!("Next: {} ({} pts)", next.title, (next.min_rating - rating).max(0)),
                pct,
            )
        } else {
            ("Max Rank: Tesla God!".to_string(), 100)
        };

        let matches_played = self.profile.stats.matches;
        let win_rate = (wins * 100).checked_div(matches_played).unwrap_or(0).min(100);
        let best_streak = self.profile.stats.best_streak;

        body.set_inner_html(&format!(
            r##"
            <div class="title-applet-screen">
              <div class="title-banner-bar">
                <img src="./assets/images/classic-logo.svg" alt="TESLATRON" class="title-logo-img" />
                <div class="title-banner-meta">
                  <div><strong>Ninja Games Classic Arcade</strong> · Est. 2000</div>
                  <div>4 Classic + 4 Modern Arenas · 35,937 Faces · Controller Ready</div>
                </div>
              </div>

              <div class="title-main-split">
                <div class="title-left-col">
                  <div class="title-menu-panel">
                    <div class="applet-panel-head"><span>Main Menu</span></div>
                    <div class="title-menu-body">
                      <button type="button" class="btn-arcade-primary" data-action="nav" data-val="lobby">
                        PLAY ARENA &raquo;
                      </button>
                      <button type="button" class="btn-arcade-green" data-action="quick-match">
                        QUICK 4P MATCH &raquo;
                      </button>
                      <div class="title-menu-row">
                        <button type="button" class="btn-arcade-secondary" data-action="nav" data-val="lab">CHARACTER LAB</button>
                        <button type="button" class="btn-arcade-secondary" data-action="nav" data-val="settings">SETTINGS</button>
                      </div>
                      <div class="title-menu-row">
                        <button type="button" class="btn-arcade-secondary" data-action="nav" data-val="manual">HOW TO PLAY</button>
                        <button type="button" class="btn-arcade-secondary" data-action="nav" data-val="about">HALL OF FAME</button>
                      </div>
                      <button type="button" class="btn-arcade-secondary" data-action="nav" data-val="wiki">
                        TESLATRON WIKI &amp; HISTORY
                      </button>
                    </div>
                  </div>

                  <div class="title-id-wrap">
                    <div class="applet-panel-head"><span>Pilot Card</span><span class="head-sub">{rating} pts</span></div>
                    <div class="title-id-inner">
                      <div class="title-id-card" style="background:{dark_bg};">
                        <div class="title-id-name">
                          <span>{pname}</span>
                          <span class="rank-pill" style="background:{rcol};">{rank}</span>
                        </div>
                        <div class="title-id-body">
                          <canvas class="title-id-face" id="title-face-canvas" width="58" height="78"></canvas>
                          <canvas class="title-id-robot" id="title-robot-canvas" width="62" height="92"></canvas>
                        </div>
                      </div>
                      <div class="title-pilot-stats">
                        <div class="title-stat-cell">
                          <span class="title-stat-val">{matches_played}</span>
                          <span class="title-stat-lbl">Matches</span>
                        </div>
                        <div class="title-stat-cell">
                          <span class="title-stat-val">{win_rate}%</span>
                          <span class="title-stat-lbl">Win Rate</span>
                        </div>
                        <div class="title-stat-cell">
                          <span class="title-stat-val">{best_streak}W</span>
                          <span class="title-stat-lbl">Streak</span>
                        </div>
                      </div>
                      <div class="title-rank-strip">
                        <span><strong>{wins}</strong> Wins · <strong>{kos}</strong> KOs</span>
                        <button type="button" class="btn-mini" data-action="nav" data-val="lab">Edit &raquo;</button>
                      </div>
                    </div>
                  </div>
                </div>

                <div class="title-demo-panel">
                  <div class="applet-panel-head">
                    <span>Live Arena Preview (Standard)</span>
                    <button type="button" class="btn-mini" id="demo-pause-btn" data-action="toggle-demo-pause" style="padding:0 6px; font-size:10px;">Pause</button>
                  </div>
                  <div class="title-demo-stage">
                    <canvas class="title-demo-canvas" id="title-bg-canvas" width="{gw}" height="{gh}"></canvas>
                  </div>
                </div>

                <div class="title-hof-panel">
                  <div class="applet-panel-head">
                    <span>Hall of Fame Ladder</span>
                    <button type="button" class="btn-mini" data-action="nav" data-val="about" style="padding:0 6px; font-size:10px;">Full &raquo;</button>
                  </div>
                  <div class="title-hof-body">
                    <div class="title-hof-sub">
                      <span>GlobalFun Top Pilots</span>
                      <strong>You: #{your_pos}</strong>
                    </div>
                    <div class="title-hof-list">{hof_rows_html}</div>
                    <div class="title-hof-milestones">
                      <div class="title-hof-mile-head">Top Arena Rank Targets</div>
                      <div class="title-hof-mile-row">
                        <span class="rank-pill" style="background:#e6a100;">Tesla God</span>
                        <span><strong>2250+</strong> pts</span>
                      </div>
                      <div class="title-hof-mile-row">
                        <span class="rank-pill" style="background:#b8860b;">Teslatron Master</span>
                        <span><strong>2000+</strong> pts</span>
                      </div>
                      <div class="title-hof-mile-row">
                        <span class="rank-pill" style="background:#c92a2a;">High Voltage</span>
                        <span><strong>1780+</strong> pts</span>
                      </div>
                      <div class="title-hof-mile-row">
                        <span class="rank-pill" style="background:#d9480f;">Lightning Ace</span>
                        <span><strong>1550+</strong> pts</span>
                      </div>
                    </div>
                    <div class="title-hof-progress">
                      <div class="title-hof-prog-row">
                        <span class="rank-pill" style="background:{rcol};">{rank}</span>
                        <span>{progress_lbl}</span>
                      </div>
                      <div class="rank-progress-track">
                        <div class="rank-progress-fill" style="width:{progress_pct}%;"></div>
                      </div>
                    </div>
                  </div>
                </div>
              </div>

              <div class="title-controls-bar">
                <span><strong>Controls:</strong> {controls_summary}</span>
                <span>Press <strong>M</strong> to mute · <strong>1–4</strong> Quick Taunts</span>
              </div>
            </div>
            "##,
            dark_bg = dark_bg,
            pname = escape_html(&self.profile.name),
            rcol = tier.color,
            rank = escape_html(tier.title),
            rating = rating,
            matches_played = matches_played,
            win_rate = win_rate,
            best_streak = best_streak,
            wins = wins,
            kos = kos,
            gw = GAME_WIDTH,
            gh = GAME_HEIGHT,
            your_pos = your_pos,
            hof_rows_html = hof_rows_html,
            progress_lbl = escape_html(&progress_lbl),
            progress_pct = progress_pct,
            controls_summary = escape_html(&controls_summary),
        ));

        if let Some(fc) = self
            .doc
            .get_element_by_id("title-face-canvas")
            .and_then(|e| e.dyn_into::<HtmlCanvasElement>().ok())
        {
            self.atlas.render_face(&self.doc, &self.profile.face, &fc, false);
        }
        if let Some(rc) = self
            .doc
            .get_element_by_id("title-robot-canvas")
            .and_then(|e| e.dyn_into::<HtmlCanvasElement>().ok())
        {
            if let Some(set) = self.atlas.get_robot_set(suit.cache_key()) {
                draw_canvas_centered(&rc, &set.victory[1]);
            }
        }

        self.demo_paused = false;
        self.demo_canvas = self
            .doc
            .get_element_by_id("title-bg-canvas")
            .and_then(|e| e.dyn_into::<HtmlCanvasElement>().ok());
        self.demo_game = Some(Game::new_demo());
    }

    // -------------------------------------------------------------------------
    // SCREEN 2: REIMAGINED CLASSIC APPLET LOBBY & MAP ROOM
    // -------------------------------------------------------------------------
    pub(super) fn render_lobby_screen(&mut self, body: &Element) {
        self.room.sync_vote_seats();
        let has_open = self.room.seats.len() < self.room.max_players;
        let has_p2 = self.room.seats.iter().any(|s| s.local_player_index == Some(1));
        let has_bots = self.room.seats.iter().any(|s| s.is_bot);
        let can_start = self.room.seats.len() >= 2;
        let total_votes = self.room.map_votes.total_votes();
        let (best_votes, leaders) = self.room.map_votes.leaders();

        let mut seats_html = String::new();
        for i in 0..self.room.max_players {
            if let Some(seat) = self.room.seats.get(i) {
                let dark_bg = seat.suit.shaded_bg(0.58);
                let base_role = if seat.is_host {
                    if has_p2 {
                        "Host (P1)"
                    } else {
                        "Host"
                    }
                } else if seat.local_player_index == Some(1) {
                    "Local Player 2"
                } else {
                    match seat.difficulty {
                        Difficulty::Easy => "Casual bot",
                        Difficulty::Normal => "Balanced bot",
                        Difficulty::Hard => "Tactical bot",
                        Difficulty::Master => "Master bot",
                    }
                };
                let role_txt = match self.room.map_votes.vote_for_seat(seat.id) {
                    Some(voted) => format!("{base_role} · Vote: {}", voted.name()),
                    None => base_role.to_string(),
                };
                let (face_attr, right_btns) = if seat.is_host {
                    (
                        "".to_string(),
                        r#"<button type="button" class="btn-mini" data-action="nav" data-val="lab">edit</button>"#.to_string(),
                    )
                } else if seat.is_bot {
                    (
                        format!(
                            r#"clickable" data-action="lobby-cycle-face" data-val="{i}" title="Click to shuffle face"#
                        ),
                        format!(
                            r#"<button type="button" class="bot-lvl-btn lvl-{lvl}" data-action="lobby-cycle-diff" data-val="{i}" title="Click to cycle bot AI level">{badge}</button>
                               <button type="button" class="lobby-suit-btn" style="background:{hex};" data-action="lobby-cycle-suit" data-val="{i}" title="Cycle suit color"></button>
                               <button type="button" class="btn-mini danger" data-action="lobby-remove-seat" data-val="{sid}">kick</button>"#,
                            lvl = seat.difficulty.level(),
                            badge = seat.difficulty.badge_label(),
                            hex = escape_html(&seat.suit.hex),
                            i = i,
                            sid = seat.id,
                        ),
                    )
                } else {
                    (
                        format!(
                            r#"clickable" data-action="lobby-cycle-face" data-val="{i}" title="Click to shuffle face"#
                        ),
                        format!(
                            r#"<button type="button" class="lobby-suit-btn" style="background:{hex};" data-action="lobby-cycle-suit" data-val="{i}" title="Cycle suit color"></button>
                               <button type="button" class="btn-mini danger" data-action="lobby-remove-seat" data-val="{sid}">kick</button>"#,
                            hex = escape_html(&seat.suit.hex),
                            i = i,
                            sid = seat.id,
                        ),
                    )
                };
                seats_html.push_str(&format!(
                    r#"<div class="lobby-seat-row" style="background:{bg};">
                      <canvas class="lobby-seat-face {face_attr}" data-seat-idx="{i}" width="58" height="78"></canvas>
                      <div class="lobby-seat-info">
                        <div class="lobby-seat-nameplate">{name}</div>
                        <div class="lobby-seat-meta">{role}</div>
                      </div>
                      {btn}
                    </div>"#,
                    bg = dark_bg,
                    face_attr = face_attr,
                    i = i,
                    name = escape_html(&seat.name),
                    role = escape_html(&role_txt),
                    btn = right_btns,
                ));
            } else {
                seats_html.push_str(&format!(
                    r#"<div class="lobby-seat-row open">
                      <canvas class="lobby-seat-face" data-open-seat="true" width="58" height="78"></canvas>
                      <div class="lobby-seat-info">
                        <div class="lobby-seat-meta">Seat {} — Open</div>
                      </div>
                      <button type="button" class="btn-mini" data-action="lobby-add-bot">+ Bot</button>
                    </div>"#,
                    i + 1
                ));
            }
        }

        let render_map_cards = |maps: &[MapId]| -> String {
            let mut html = String::new();
            for &m in maps {
                let count = self.room.map_votes.count_for(m);
                let is_leader = best_votes > 0 && leaders.contains(&m);
                let my_vote = self
                    .room
                    .map_votes
                    .vote_for_seat(self.room.active_voter_seat_id)
                    == Some(m);
                let mut pips_html = String::new();
                for voter_id in self.room.map_votes.voters_for(m) {
                    if let Some(seat) = self.room.seats.iter().find(|s| s.id == voter_id) {
                        pips_html.push_str(&format!(
                            r#"<span class="vote-pip" style="background:{hex};" title="{name}"></span>"#,
                            hex = escape_html(&seat.suit.hex),
                            name = escape_html(&seat.name),
                        ));
                    }
                }
                let badge = if count > 0 {
                    format!(r#"<span class="vote-count-badge">{count}</span>"#)
                } else {
                    String::new()
                };
                html.push_str(&format!(
                    r#"<button type="button" class="map-card-btn {sel} {mine}" data-action="lobby-vote-map" data-val="{slug}" title="{desc}">
                      <canvas class="map-card-canvas" data-preview-map="{slug}" width="156" height="132"></canvas>
                      <div class="map-card-foot">
                        <span class="map-card-name">{name}</span>
                        <span class="map-card-votes">{pips}{badge}</span>
                      </div>
                    </button>"#,
                    sel = if is_leader { "selected" } else { "" },
                    mine = if my_vote { "my-vote" } else { "" },
                    slug = m.slug(),
                    desc = escape_html(m.description()),
                    name = escape_html(m.name()),
                    pips = pips_html,
                    badge = badge,
                ));
            }
            html
        };
        let classic_map_cards = render_map_cards(&MapId::CLASSIC);
        let modern_map_cards = render_map_cards(&MapId::MODERN);

        // Voter bar above the map grids
        let voter_left = if has_p2 {
            let mut btns = String::from(r#"<span class="vote-bar-label">Vote as:</span>"#);
            for seat in &self.room.seats {
                if !seat.is_bot {
                    let active = if seat.id == self.room.active_voter_seat_id {
                        "selected"
                    } else {
                        ""
                    };
                    let lbl = if seat.is_host { "You" } else { "P2" };
                    btns.push_str(&format!(
                        r#"<button type="button" class="btn-mini {active}" data-action="lobby-set-voter" data-val="{sid}">{lbl}</button>"#,
                        active = active,
                        sid = seat.id,
                        lbl = lbl,
                    ));
                }
            }
            btns
        } else {
            r#"<span class="vote-bar-label">Click a map to vote or clear</span>"#.to_string()
        };

        let bots_vote_btn = if has_bots {
            r#"<button type="button" class="btn-mini" data-action="lobby-bots-vote" title="Let bots cast random map votes">Bots Vote</button>"#
        } else {
            ""
        };
        let clear_votes_btn = if total_votes > 0 {
            r#"<button type="button" class="btn-mini" data-action="lobby-clear-votes" title="Clear all votes for Random map">Clear</button>"#
        } else {
            ""
        };

        let vote_head_sub = if total_votes == 0 {
            if self.room.is_pure_classic() {
                "No votes = Random Classic".to_string()
            } else {
                "No votes = Random".to_string()
            }
        } else if leaders.len() == 1 {
            leaders[0].description().to_string()
        } else {
            "Ties break randomly".to_string()
        };

        let mut max_btns = String::new();
        for n in 2..=5 {
            max_btns.push_str(&format!(
                r#"<button type="button" class="seg-btn {sel}" data-action="lobby-set-max" data-val="{n}">{n}</button>"#,
                sel = if self.room.max_players == n { "selected" } else { "" },
                n = n,
            ));
        }

        let uniform_diff = self.room.uniform_bot_difficulty();

        body.set_inner_html(&format!(
            r##"
            <div class="applet-subscreen">
              <div class="applet-toolbar">
                <h2>Match Lobby · <span style="color:var(--action-red);">{vote_summary}</span></h2>
                <div style="display:flex; gap:6px;">
                  {fill_btn}
                  {p2_btn}
                </div>
              </div>

              <div class="lobby-grid">
                <div class="lobby-left-col">
                  <div class="applet-panel">
                    <div class="applet-panel-head"><span>Room Settings</span></div>
                    <div class="applet-panel-body">
                      <div class="lobby-settings-grid">
                        <div>
                          <span class="field-label">Max Players</span>
                          <div class="seg-btn-row">{max_btns}</div>
                        </div>
                        <div>
                          <span class="field-label">Match Timer</span>
                          <div class="seg-btn-row">
                            <button type="button" class="seg-btn {t4}" data-action="lobby-set-timer" data-val="4">4:00</button>
                            <button type="button" class="seg-btn {t20}" data-action="lobby-set-timer" data-val="20">20:00 Classic</button>
                          </div>
                        </div>
                        <div class="lobby-settings-wide lobby-settings-divider">
                          <span class="field-label">Bot AI Level</span>
                          <div class="seg-btn-row">
                            <button type="button" class="seg-btn {d1}" data-action="lobby-set-diff" data-val="easy">Lv.1 Easy</button>
                            <button type="button" class="seg-btn {d2}" data-action="lobby-set-diff" data-val="normal">Lv.2 Normal</button>
                            <button type="button" class="seg-btn {d3}" data-action="lobby-set-diff" data-val="hard">Lv.3 Hard</button>
                            <button type="button" class="seg-btn {d4}" data-action="lobby-set-diff" data-val="master">Lv.4 Master</button>
                            <button type="button" class="seg-btn {dmix}" data-action="lobby-set-diff" data-val="mixed">Mixed</button>
                          </div>
                        </div>
                        <div class="lobby-settings-wide lobby-settings-divider">
                          <span class="field-label">Custom Rules <span class="custom-tag">CUSTOM</span></span>
                          <div class="seg-btn-row">
                            <button type="button" class="seg-btn {ck}" data-action="lobby-toggle-custom" data-val="kick" title="Walk into bombs to kick & slide them down corridors">Bomb Kick</button>
                            <button type="button" class="seg-btn {cl}" data-action="lobby-toggle-custom" data-val="loot" title="2x power-up drop rate from destroyed blocks">2× Loot</button>
                            <button type="button" class="seg-btn {cm}" data-action="lobby-toggle-custom" data-val="mega" title="Start every player with 3 Bombs, 4 Range, 3 Speed">Mega Start</button>
                            <button type="button" class="seg-btn {cp}" data-action="lobby-toggle-custom" data-val="polish" title="First Blood / Double KO callouts, bot banter, 1-4 quick taunts & awards">Callouts</button>
                            <button type="button" class="seg-btn {cclassic}" data-action="lobby-toggle-custom" data-val="classic" title="Turn off all custom features for 100% pure 2002 rules">Pure 2002</button>
                          </div>
                        </div>
                        <div class="lobby-settings-wide lobby-settings-divider" style="display:flex; align-items:center; justify-content:space-between;">
                          <label style="display:flex; align-items:center; gap:6px; font-size:11.5px; font-weight:700; cursor:pointer;">
                            <input type="checkbox" id="lobby-sd-chk" {sd} style="accent-color:var(--action-red);" />
                            Sudden Death (0:30)
                          </label>
                          <span style="font-size:10.5px; color:#4f4c45;">{rules_summary}</span>
                        </div>
                      </div>
                    </div>
                  </div>

                  <div class="applet-panel" style="flex:1;">
                    <div class="applet-panel-head">
                      <span>Players ({cur}/{max})</span>
                      <span class="head-sub">Click face, Lv, or color to edit</span>
                    </div>
                    <div class="applet-panel-body">
                      <div class="lobby-seats-list">{seats_html}</div>
                    </div>
                  </div>
                </div>

                <div class="lobby-right-col">
                  <div class="applet-panel">
                    <div class="applet-panel-head">
                      <span>Map Vote</span>
                      <span class="head-sub">{vote_head_sub}</span>
                    </div>
                    <div class="applet-panel-body">
                      <div class="map-vote-bar">
                        <div class="map-vote-bar-left">{voter_left}</div>
                        <div class="map-vote-bar-right">{bots_vote_btn}{clear_votes_btn}</div>
                      </div>

                      <div class="map-era-head">
                        <span class="era-tag classic">CLASSIC</span>
                        <span>Original 2002</span>
                      </div>
                      <div class="map-grid-4">{classic_map_cards}</div>

                      <div class="map-era-head modern">
                        <span class="era-tag modern">MODERN</span>
                        <span>Restoration <span class="custom-tag">CUSTOM</span></span>
                      </div>
                      <div class="map-grid-4">{modern_map_cards}</div>
                    </div>
                  </div>

                  <div class="applet-panel" style="flex:1;">
                    <div class="applet-panel-head"><span>Room Chat</span></div>
                    <div class="lobby-chat-box" id="lobby-chat-messages"></div>
                    <form class="lobby-chat-form" id="lobby-chat-form">
                      <input type="text" class="text-input" id="lobby-chat-input" placeholder="Say hello..." maxlength="120" autocomplete="off" />
                      <button type="submit" class="btn-mini">Send</button>
                    </form>
                  </div>
                </div>
              </div>

              <div class="lobby-footer-bar">
                <div class="lobby-footer-left">
                  <button type="button" class="btn-arcade-secondary" data-action="nav" data-val="title">&laquo; Title Screen</button>
                  <button type="button" class="btn-arcade-secondary" data-action="nav" data-val="settings">Settings &amp; Controls</button>
                </div>
                <button type="button" class="btn-arcade-primary" data-action="start-match" {dis}>START GAME &raquo;</button>
              </div>
            </div>
            "##,
            vote_summary = escape_html(&self.room.vote_summary_label()),
            fill_btn = if has_open {
                r#"<button type="button" class="btn-mini" data-action="lobby-fill-bots">+ Fill Bots</button>"#
            } else {
                ""
            },
            p2_btn = if has_open && !has_p2 {
                r#"<button type="button" class="btn-mini" data-action="lobby-add-p2">+ Local P2 (Keys/Pad)</button>"#
            } else {
                ""
            },
            max_btns = max_btns,
            d1 = if uniform_diff == Some(Difficulty::Easy) { "selected" } else { "" },
            d2 = if uniform_diff == Some(Difficulty::Normal) { "selected" } else { "" },
            d3 = if uniform_diff == Some(Difficulty::Hard) { "selected" } else { "" },
            d4 = if uniform_diff == Some(Difficulty::Master) { "selected" } else { "" },
            dmix = if has_bots && uniform_diff.is_none() { "selected" } else { "" },
            ck = if self.room.custom_rules.kick_bombs { "selected" } else { "" },
            cl = if self.room.custom_rules.hyper_loot { "selected" } else { "" },
            cm = if self.room.custom_rules.mega_start { "selected" } else { "" },
            cp = if self.room.custom_rules.arcade_polish { "selected" } else { "" },
            cclassic = if self.room.custom_rules == crate::custom::CustomRules::pure_classic() {
                "selected"
            } else {
                ""
            },
            rules_summary = escape_html(&self.room.custom_rules.active_summary()),
            t4 = if self.room.duration_mins == 4 { "selected" } else { "" },
            t20 = if self.room.duration_mins == 20 { "selected" } else { "" },
            sd = if self.room.sudden_death { "checked" } else { "" },
            cur = self.room.seats.len(),
            max = self.room.max_players,
            seats_html = seats_html,
            vote_head_sub = escape_html(&vote_head_sub),
            voter_left = voter_left,
            bots_vote_btn = bots_vote_btn,
            clear_votes_btn = clear_votes_btn,
            classic_map_cards = classic_map_cards,
            modern_map_cards = modern_map_cards,
            dis = if can_start { "" } else { "disabled" },
        ));

        if let Ok(nodes) = body.query_selector_all("[data-seat-idx]") {
            for i in 0..nodes.length() {
                if let Some(c) = nodes.item(i).and_then(|n| n.dyn_into::<HtmlCanvasElement>().ok()) {
                    if let Ok(idx) = c.get_attribute("data-seat-idx").unwrap_or_default().parse::<usize>() {
                        if let Some(seat) = self.room.seats.get(idx) {
                            self.atlas.render_face(&self.doc, &seat.face, &c, false);
                        }
                    }
                }
            }
        }
        if let Ok(nodes) = body.query_selector_all("[data-open-seat]") {
            for i in 0..nodes.length() {
                if let Some(c) = nodes.item(i).and_then(|n| n.dyn_into::<HtmlCanvasElement>().ok()) {
                    draw_canvas_fit(&c, &self.atlas.open_seat_avatar);
                }
            }
        }
        if let Ok(nodes) = body.query_selector_all("[data-preview-map]") {
            for i in 0..nodes.length() {
                if let Some(c) = nodes.item(i).and_then(|n| n.dyn_into::<HtmlCanvasElement>().ok()) {
                    let slug = c.get_attribute("data-preview-map").unwrap_or_default();
                    ArenaRenderer::render_map_preview(&c, MapId::from_slug(&slug), &self.atlas);
                }
            }
        }
        self.sync_lobby_chat_dom();
    }

    pub(super) fn sync_lobby_chat_dom(&self) {
        let Some(el) = self.doc.get_element_by_id("lobby-chat-messages") else {
            return;
        };
        let mut html = String::new();
        for m in &self.room.chat {
            if m.is_system {
                html.push_str(&format!(
                    r#"<div class="chat-row"><span style="color:#4b473e;">{}</span><span class="chat-time">{}</span></div>"#,
                    escape_html(&m.text),
                    escape_html(&m.time)
                ));
            } else {
                html.push_str(&format!(
                    r#"<div class="chat-row"><span><strong>{}:</strong> {}</span><span class="chat-time">{}</span></div>"#,
                    escape_html(m.author.as_deref().unwrap_or("Player")),
                    escape_html(&m.text),
                    escape_html(&m.time)
                ));
            }
        }
        el.set_inner_html(&html);
        el.set_scroll_top(el.scroll_height());
    }

    // -------------------------------------------------------------------------
    // SCREEN 3: CHARACTER LAB (3-PART FACE SLICER + LIVE RGB SUIT PAINT BAY)
    // -------------------------------------------------------------------------
    pub(super) fn render_lab_screen(&mut self, body: &Element) {
        let draft = self
            .lab_draft
            .get_or_insert_with(|| LabDraft::from_profile(&self.profile));

        let suit_swatches: String = SUIT_PRESETS
            .iter()
            .map(|(lbl, hex)| {
                format!(
                    r#"<button type="button" class="swatch-btn {sel}" style="background:{hex};" title="{lbl}" data-action="lab-suit" data-val="{hex}"></button>"#,
                    sel = if draft.suit_hex.eq_ignore_ascii_case(hex) { "selected" } else { "" },
                )
            })
            .collect();

        // [CUSTOM FEATURE] Helmet face glass (visor) preset swatches
        let visor_swatches: String = VISOR_PRESETS
            .iter()
            .map(|(lbl, hex)| {
                format!(
                    r#"<button type="button" class="swatch-btn visor-swatch {sel}" style="background-color:{hex};" title="{lbl}" data-action="lab-visor" data-val="{hex}"></button>"#,
                    sel = if draft.visor_hex.eq_ignore_ascii_case(hex) { "selected" } else { "" },
                )
            })
            .collect();

        body.set_inner_html(&format!(
            r##"
            <div class="applet-subscreen">
              <div class="applet-toolbar">
                <h2>Character Lab</h2>
                <button type="button" class="btn-mini" data-action="lab-random-all">Randomize All</button>
              </div>

              <div class="lab-grid">
                <div class="applet-panel">
                  <div class="applet-panel-head">
                    <span>Live Preview</span>
                  </div>
                  <div class="lab-stage">
                    <div class="lab-face-frame">
                      <canvas class="lab-face-big" id="lab-face-canvas" width="116" height="156"></canvas>
                    </div>
                    <div class="lab-pedestal">
                      <canvas class="lab-rb-side" id="lab-rb-left" width="54" height="92"></canvas>
                      <canvas class="lab-rb-front" id="lab-rb-down" width="62" height="92"></canvas>
                      <canvas class="lab-rb-side" id="lab-rb-right" width="54" height="92"></canvas>
                      <canvas class="lab-rb-front" id="lab-rb-win" width="62" height="92"></canvas>
                    </div>
                    <div style="font-size:11px; color:#4b473e; text-align:center;">
                      Left · Front · Right · Victory
                    </div>
                  </div>
                </div>

                <div class="applet-panel">
                  <div class="applet-panel-head"><span>Customization</span></div>
                  <div class="applet-panel-body lab-controls-body">
                    <div>
                      <label class="field-label" for="lab-name-input">Callsign</label>
                      <input type="text" id="lab-name-input" class="text-input" maxlength="20" value="{name}" />
                    </div>

                    <div>
                      <span class="field-label">Suit Color</span>
                      <div class="swatch-row">
                        {suits}
                        <label class="custom-color-wrap" title="Custom RGB suit color">
                          <input type="color" id="lab-color-picker" class="custom-color-input" value="{suit_hex}" />
                          <span>custom</span>
                        </label>
                      </div>
                    </div>

                    <div>
                      <span class="field-label">Face Glass <span class="custom-tag">CUSTOM</span></span>
                      <div class="swatch-row">
                        {visors}
                        <label class="custom-color-wrap" title="Custom RGB face glass color">
                          <input type="color" id="lab-visor-picker" class="custom-color-input" value="{visor_hex}" />
                          <span>custom</span>
                        </label>
                      </div>
                    </div>

                    <div>
                      <span class="field-label">Face Parts (35,937 combos)</span>
                      <div class="face-stepper-row">
                        <span class="face-stepper-label">Hair / Hat</span>
                        <button type="button" class="face-stepper-btn" data-action="lab-part" data-val="top:-1">&lsaquo;</button>
                        <span class="face-stepper-val">{top_n} / {fc}</span>
                        <button type="button" class="face-stepper-btn" data-action="lab-part" data-val="top:+1">&rsaquo;</button>
                      </div>
                      <div class="face-stepper-row">
                        <span class="face-stepper-label">Eyes / Shades</span>
                        <button type="button" class="face-stepper-btn" data-action="lab-part" data-val="mid:-1">&lsaquo;</button>
                        <span class="face-stepper-val">{mid_n} / {fc}</span>
                        <button type="button" class="face-stepper-btn" data-action="lab-part" data-val="mid:+1">&rsaquo;</button>
                      </div>
                      <div class="face-stepper-row">
                        <span class="face-stepper-label">Mouth / Shirt</span>
                        <button type="button" class="face-stepper-btn" data-action="lab-part" data-val="bot:-1">&lsaquo;</button>
                        <span class="face-stepper-val">{bot_n} / {fc}</span>
                        <button type="button" class="face-stepper-btn" data-action="lab-part" data-val="bot:+1">&rsaquo;</button>
                      </div>
                      <div style="display:flex; gap:8px; margin-top:6px;">
                        <button type="button" class="btn-mini" data-action="lab-match-face">Match Full Face</button>
                        <button type="button" class="btn-mini" data-action="lab-random-face">Shuffle Parts</button>
                      </div>
                    </div>
                  </div>
                </div>
              </div>

              <div class="lobby-footer-bar">
                <button type="button" class="btn-arcade-secondary" data-action="nav" data-val="title">&laquo; Cancel</button>
                <button type="button" class="btn-arcade-primary" data-action="lab-save">Save Pilot &raquo;</button>
              </div>
            </div>
            "##,
            name = escape_html(&draft.name),
            suits = suit_swatches,
            suit_hex = escape_html(&draft.suit_hex),
            visors = visor_swatches,
            visor_hex = escape_html(&draft.visor_hex),
            top_n = (draft.face.top % FACE_COUNT) + 1,
            mid_n = (draft.face.mid % FACE_COUNT) + 1,
            bot_n = (draft.face.bot % FACE_COUNT) + 1,
            fc = FACE_COUNT,
        ));

        self.paint_lab_previews();
    }

    pub(super) fn paint_lab_previews(&mut self) {
        let Some(ref draft) = self.lab_draft else { return };
        let face = draft.face;
        let suit = SuitColor::from_hex_and_visor(&draft.suit_hex, "Custom", &draft.visor_hex);
        self.atlas.ensure_robot_set(&self.doc, &suit);

        if let Some(fc) = self
            .doc
            .get_element_by_id("lab-face-canvas")
            .and_then(|e| e.dyn_into::<HtmlCanvasElement>().ok())
        {
            self.atlas.render_face(&self.doc, &face, &fc, false);
        }
        self.paint_lab_robots();
    }

    pub(super) fn paint_lab_robots(&mut self) {
        let Some(ref draft) = self.lab_draft else { return };
        let suit = SuitColor::from_hex_and_visor(&draft.suit_hex, "Custom", &draft.visor_hex);
        self.atlas.ensure_robot_set(&self.doc, &suit);

        let step = (self.lab_anim_elapsed * 4.5) as usize;
        const WALK_SEQ: [usize; 8] = [0, 1, 2, 3, 4, 3, 2, 1];
        let wf = WALK_SEQ[step % WALK_SEQ.len()];
        let vf = step % 3;

        if let Some(set) = self.atlas.get_robot_set(suit.cache_key()) {
            for (id, src) in [
                ("lab-rb-left", set.walk_frame(Direction::Left, wf)),
                ("lab-rb-down", set.walk_frame(Direction::Down, wf)),
                ("lab-rb-right", set.walk_frame(Direction::Right, wf)),
                ("lab-rb-win", &set.victory[vf]),
            ] {
                if let Some(c) = self
                    .doc
                    .get_element_by_id(id)
                    .and_then(|e| e.dyn_into::<HtmlCanvasElement>().ok())
                {
                    draw_canvas_centered(&c, src);
                }
            }
        }
    }

    // -------------------------------------------------------------------------
    // SCREEN 4: HOW TO PLAY MANUAL
    // -------------------------------------------------------------------------
    pub(super) fn render_manual_screen(&self, body: &Element) {
        let cb = &self.profile.controls;
        let p1_move = format_p1_move_keys(cb);
        let p1_bomb = format_key_code(&cb.p1.bomb);
        let k_chat = format_key_code(&cb.chat);
        let k_pause = format_key_code(&cb.pause);
        let k_mute = format_key_code(&cb.mute);
        let p2_move = format!(
            "{}/{}/{}/{}",
            format_key_code(&cb.p2.up),
            format_key_code(&cb.p2.down),
            format_key_code(&cb.p2.left),
            format_key_code(&cb.p2.right),
        );
        let p2_bomb = format_key_code(&cb.p2.bomb);
        let gp_bomb = format_gamepad_button(cb.gamepad.bomb_btn);

        body.set_inner_html(&format!(
            r##"
            <div class="applet-subscreen">
              <div class="applet-toolbar">
                <h2>How to Play</h2>
                <div style="display:flex; gap:6px;">
                  <button type="button" class="btn-mini" data-action="nav" data-val="settings">Settings &amp; Controls</button>
                  <button type="button" class="btn-mini" data-action="nav" data-val="lobby">Go to Lobby &raquo;</button>
                </div>
              </div>

              <div class="manual-grid">
                <div class="applet-panel">
                  <div class="applet-panel-head"><span>Controls</span><span class="head-sub">Remappable in Settings</span></div>
                  <div class="applet-panel-body" style="display:flex; flex-direction:column;">
                    <div class="manual-ctrl-row">
                      <strong>Move (Solo)</strong>
                      <span class="keycap">{p1_move}</span>
                    </div>
                    <div class="manual-ctrl-row">
                      <strong>Plant Bomb (P1)</strong>
                      <span class="keycap" style="min-width:86px;">{p1_bomb}</span>
                    </div>
                    <div class="manual-ctrl-row">
                      <strong>Speech Bubble</strong>
                      <span class="keycap" style="min-width:86px;">{k_chat}</span>
                    </div>
                    <div class="manual-ctrl-row">
                      <strong>Pause / Mute</strong>
                      <span><span class="keycap">{k_pause}</span> <span class="keycap">Esc</span> / <span class="keycap">{k_mute}</span></span>
                    </div>
                    <div class="manual-ctrl-row">
                      <strong>Local Player 2</strong>
                      <span><span class="keycap">{p2_move}</span> + <span class="keycap">{p2_bomb}</span></span>
                    </div>
                    <div class="manual-ctrl-row">
                      <strong>Gamepad</strong>
                      <span><span class="keycap">D-Pad / Stick</span> + <span class="keycap">{gp_bomb}</span></span>
                    </div>
                  </div>
                </div>

                <div class="applet-panel">
                  <div class="applet-panel-head"><span>Power-Ups</span><span class="head-sub">Inside blue blocks</span></div>
                  <div class="applet-panel-body">
                    <div class="powerup-manual-list">
                      <div class="powerup-manual-card">
                        <canvas class="manual-pu" data-pu="bomb" width="33" height="32"></canvas>
                        <div><strong>Extra Bomb</strong><div style="font-size:11px; color:#4f4c45;">+1 bomb slot (max 7).</div></div>
                      </div>
                      <div class="powerup-manual-card">
                        <canvas class="manual-pu" data-pu="lightning" width="33" height="32"></canvas>
                        <div><strong>Longer Blasts</strong><div style="font-size:11px; color:#4f4c45;">+1 beam tile range (max 7).</div></div>
                      </div>
                      <div class="powerup-manual-card">
                        <canvas class="manual-pu" data-pu="boot" width="33" height="32"></canvas>
                        <div><strong>Speed Boost</strong><div style="font-size:11px; color:#4f4c45;">Faster movement speed.</div></div>
                      </div>
                      <div class="powerup-manual-card">
                        <canvas class="manual-pu" data-pu="heart" width="33" height="32"></canvas>
                        <div><strong>Extra Life</strong><div style="font-size:11px; color:#4f4c45;">+1 red heart (max 7).</div></div>
                      </div>
                    </div>
                  </div>
                </div>
              </div>

              <div class="applet-panel">
                <div class="applet-panel-head"><span>Tips &amp; Quirks</span></div>
                <div class="applet-panel-body" style="font-size:11.5px; color:#2b2923; display:flex; flex-direction:column; gap:5px; line-height:1.42;">
                  <div>• No Lobby votes picks a random map (Classic-only in <strong>Pure 2002</strong>).</div>
                  <div>• Blasts chain-detonate bombs instantly, destroy exposed power-ups, and stun-lock targets (follow-up blasts hit again and reset the zap).</div>
                  <div>• <strong>Half-Tile Glitch:</strong> hold walk from a half-tile edge into a block to walk past it on opponents&rsquo; views until you stop or take damage.</div>
                  <div>• Press <strong>1–4</strong> mid-match for quick taunts; use <strong>Mouse4 / Mouse5</strong> (or <strong>Esc</strong>) to step Back and Forward between screens.</div>
                </div>
              </div>

              <div class="lobby-footer-bar">
                <button type="button" class="btn-arcade-secondary" data-action="nav" data-val="title">&laquo; Title Screen</button>
                <button type="button" class="btn-arcade-primary" data-action="quick-match">Quick 4P Match &raquo;</button>
              </div>
            </div>
            "##,
            p1_move = escape_html(&p1_move),
            p1_bomb = escape_html(&p1_bomb),
            k_chat = escape_html(&k_chat),
            k_pause = escape_html(&k_pause),
            k_mute = escape_html(&k_mute),
            p2_move = escape_html(&p2_move),
            p2_bomb = escape_html(&p2_bomb),
            gp_bomb = escape_html(&gp_bomb),
        ));

        if let Ok(nodes) = body.query_selector_all(".manual-pu") {
            for i in 0..nodes.length() {
                if let Some(c) = nodes.item(i).and_then(|n| n.dyn_into::<HtmlCanvasElement>().ok()) {
                    let kind = match c.get_attribute("data-pu").unwrap_or_default().as_str() {
                        "bomb" => PowerUpType::Bomb,
                        "boot" => PowerUpType::Boot,
                        "heart" => PowerUpType::Heart,
                        _ => PowerUpType::Lightning,
                    };
                    draw_canvas_fit(&c, self.atlas.powerup_sprite(kind, 0));
                }
            }
        }
    }

    // -------------------------------------------------------------------------
    // SCREEN 5: GLOBALFUN-STYLE HALL OF FAME & TESLA GOD RANK LADDER
    // -------------------------------------------------------------------------
    pub(super) fn render_about_screen(&self, body: &Element) {
        let s = &self.profile.stats;
        let cur_tier = get_rank_tier(s.rating);
        let next_tier = next_rank_tier(s.rating);
        let rows = self.ranked_hof_entries();

        let mut rows_html = String::new();
        for (idx, r) in rows.iter().enumerate() {
            let pos = idx + 1;
            let tier = get_rank_tier(r.rating);
            let cls = if r.is_you { "hof-row-you" } else { "" };
            let pos_cls = hof_pos_class(pos);
            let badge = if r.is_you {
                r#" <span style="color:var(--action-red); font-size:10px;">(YOU)</span>"#
            } else {
                ""
            };
            rows_html.push_str(&format!(
                r#"<tr class="{cls}">
                  <td><span class="{pos_cls}">#{pos}</span></td>
                  <td>
                    <div class="hof-pilot-cell">
                      <canvas class="hof-face" data-hof-idx="{idx}" width="58" height="78"></canvas>
                      <span class="hof-suit-pip" style="background:{hex};"></span>
                      <span>{name}{badge}</span>
                    </div>
                  </td>
                  <td><span class="rank-pill" style="background:{rcol};">{rank}</span></td>
                  <td><strong>{rating}</strong></td>
                  <td>{wins}W / {kos}</td>
                </tr>"#,
                cls = cls,
                pos_cls = pos_cls,
                pos = pos,
                idx = idx,
                hex = escape_html(&r.suit_hex),
                name = escape_html(&r.name),
                badge = badge,
                rcol = tier.color,
                rank = escape_html(tier.title),
                rating = r.rating,
                wins = r.wins,
                kos = r.kos,
            ));
        }

        let mut ladder_html = String::new();
        for tier in RANK_TIERS.iter().rev() {
            let is_cur = tier.title == cur_tier.title;
            let cls = if is_cur { "current" } else { "" };
            let req = if tier.min_rating == 0 {
                "Start".to_string()
            } else {
                format!("{}+ pts", tier.min_rating)
            };
            ladder_html.push_str(&format!(
                r#"<div class="rank-ladder-row {cls}">
                  <span class="rank-pill" style="background:{col};">{title}</span>
                  <span>{req}</span>
                </div>"#,
                cls = cls,
                col = tier.color,
                title = escape_html(tier.title),
                req = req,
            ));
        }

        let progress_html = if let Some(nt) = next_tier {
            let span = (nt.min_rating - cur_tier.min_rating).max(1) as f64;
            let pct = (((s.rating - cur_tier.min_rating) as f64 / span) * 100.0).clamp(4.0, 100.0);
            format!(
                r#"<div class="rank-progress-wrap">
                  <div style="display:flex; justify-content:space-between;">
                    <span>Next: <strong>{nt_title}</strong></span>
                    <span>{rem} pts to go</span>
                  </div>
                  <div class="rank-progress-track">
                    <div class="rank-progress-fill" style="width:{pct:.0}%;"></div>
                  </div>
                </div>"#,
                nt_title = escape_html(nt.title),
                rem = (nt.min_rating - s.rating).max(0),
                pct = pct,
            )
        } else {
            r#"<div class="rank-progress-wrap"><strong>★ Maximum Rank Achieved — You are a Tesla God!</strong></div>"#.to_string()
        };

        body.set_inner_html(&format!(
            r##"
            <div class="applet-subscreen">
              <div class="applet-toolbar">
                <h2>Hall of Fame &amp; Arena Rankings</h2>
                <span style="display:flex; align-items:center; gap:8px; font-size:12px; font-weight:700;">
                  <span class="rank-pill" style="background:{cur_col};">{cur_title}</span>
                  <span>{rating} pts · Best Streak: {streak}W</span>
                </span>
              </div>

              <div class="hof-grid">
                <div class="applet-panel">
                  <div class="applet-panel-head">
                    <span>Classic Legends &amp; Your Standing</span>
                    <span class="head-sub">GlobalFun Era Tribute</span>
                  </div>
                  <div class="hof-table-wrap">
                    <table class="hof-table">
                      <thead>
                        <tr><th>#</th><th>Pilot</th><th>Rank</th><th>Rating</th><th>W / KO</th></tr>
                      </thead>
                      <tbody>{rows_html}</tbody>
                    </table>
                  </div>
                </div>

                <div style="display:flex; flex-direction:column; gap:10px;">
                  <div class="applet-panel">
                    <div class="applet-panel-head"><span>Rank Ladder (to Tesla God)</span></div>
                    <div class="applet-panel-body">
                      <div class="rank-ladder-list">{ladder_html}</div>
                      {progress_html}
                    </div>
                  </div>

                  <div class="applet-panel">
                    <div class="applet-panel-head"><span>History &amp; Creator Archive</span></div>
                    <div class="applet-panel-body" style="display:flex; align-items:center; justify-content:space-between; gap:8px; font-size:11.5px; color:#2b2923;">
                      <span>Read the full Ninja Games &amp; GlobalFun story, glitches, and creator credits.</span>
                      <button type="button" class="btn-mini" data-action="nav" data-val="wiki" style="flex-shrink:0; white-space:nowrap;">Open Wiki &raquo;</button>
                    </div>
                  </div>
                </div>
              </div>

              <div class="lobby-footer-bar">
                <button type="button" class="btn-arcade-secondary" data-action="nav" data-val="title">&laquo; Title Screen</button>
                <button type="button" class="btn-arcade-primary" data-action="nav" data-val="lobby">Enter Match Lobby &raquo;</button>
              </div>
            </div>
            "##,
            cur_col = cur_tier.color,
            cur_title = escape_html(cur_tier.title),
            rating = s.rating,
            streak = s.best_streak,
            rows_html = rows_html,
            ladder_html = ladder_html,
            progress_html = progress_html,
        ));

        if let Ok(nodes) = body.query_selector_all("[data-hof-idx]") {
            for i in 0..nodes.length() {
                if let Some(c) = nodes.item(i).and_then(|n| n.dyn_into::<HtmlCanvasElement>().ok()) {
                    if let Ok(idx) = c.get_attribute("data-hof-idx").unwrap_or_default().parse::<usize>() {
                        if let Some(r) = rows.get(idx) {
                            self.atlas.render_face(&self.doc, &r.face, &c, false);
                        }
                    }
                }
            }
        }
    }

    // -------------------------------------------------------------------------
    // SCREEN 6: 1:1 AUTHENTIC IN-GAME APPLET WINDOW (EXACT MATCH TO image.png!)
    // -------------------------------------------------------------------------
    pub(super) fn render_ingame_screen(&mut self, body: &Element) {
        body.set_inner_html(&format!(
            r##"
            <div class="ingame-layout">
              <aside class="ingame-sidebar" id="ingame-sidebar"></aside>

              <div class="ingame-arena-wrap">
                <canvas
                  class="ingame-arena-canvas"
                  id="match-arena-canvas"
                  width="{gw}"
                  height="{gh}"
                  role="application"
                  aria-label="Teslatron Arena"
                ></canvas>

                <form class="inline-chat-bar" id="inline-chat-form">
                  <span class="inline-chat-prompt">Chat &gt;</span>
                  <input type="text" class="inline-chat-input" id="inline-chat-input" placeholder="Type message and press ENTER (ESC to cancel)..." maxlength="60" autocomplete="off" />
                  <button type="submit" class="btn-mini">Send</button>
                </form>

                <div class="spectator-bar" id="spectator-bar">
                  <span class="spectator-label">Spectating</span>
                  <button type="button" class="btn-mini" id="spectator-speed-btn" data-action="cycle-spectator-speed">Speed: 1×</button>
                  <button type="button" class="btn-mini" data-action="exit-to-lobby">Lobby</button>
                </div>

                <div class="ingame-pause-actions" id="ingame-pause-actions">
                  <div class="end-dialog pause-dialog">
                    <div class="xp-titlebar end-dialog-titlebar">
                      <div class="xp-title-left">
                        <span class="xp-title-text">Game Paused</span>
                      </div>
                      <span class="end-outcome-badge draw">PAUSED</span>
                    </div>
                    <div class="end-dialog-body">
                      <div class="pause-info-card">
                        <div class="pause-meta-line" id="pause-match-meta">Match Paused</div>
                        <div class="pause-hint-line">Press <strong>P</strong> or <strong>Esc</strong> to resume · <strong>M</strong> to mute</div>
                      </div>
                      <div class="end-match-btn-row pause-btn-row">
                        <button type="button" class="btn-arcade-primary" data-action="toggle-pause">Resume &raquo;</button>
                        <button type="button" class="btn-arcade-secondary" data-action="rematch">Restart</button>
                        <button type="button" class="btn-arcade-secondary pause-btn-lobby" data-action="exit-to-lobby">Back to Lobby</button>
                      </div>
                    </div>
                  </div>
                </div>

                <div class="ingame-end-actions" id="ingame-end-actions">
                  <div class="end-dialog">
                    <div class="xp-titlebar end-dialog-titlebar">
                      <div class="xp-title-left">
                        <span class="xp-title-text" id="end-dialog-title">Match Complete</span>
                      </div>
                      <span class="end-outcome-badge" id="end-outcome-badge">VICTORY</span>
                    </div>
                    <div class="end-dialog-body">
                      <div class="end-winner-row">
                        <div class="end-winner-portrait-wrap" id="end-winner-portrait-wrap">
                          <canvas class="end-winner-face" id="end-winner-face" width="58" height="78"></canvas>
                        </div>
                        <div class="end-winner-info">
                          <div class="end-winner-name" id="end-winner-name">Match Over</div>
                          <div class="end-match-meta" id="end-match-meta">Classic · 0:00</div>
                        </div>
                      </div>
                      <div class="end-stats-grid">
                        <div class="end-stat-box">
                          <span class="end-stat-label">KOs</span>
                          <span class="end-stat-val" id="end-stat-kos">0</span>
                        </div>
                        <div class="end-stat-box">
                          <span class="end-stat-label">Rating</span>
                          <span class="end-stat-val" id="end-stat-rating">1000</span>
                        </div>
                        <div class="end-stat-box">
                          <span class="end-stat-label">Rank</span>
                          <span class="end-stat-val" id="end-stat-rank">Rookie Spark</span>
                        </div>
                      </div>
                      <div class="end-award-row" id="end-award-row" style="display: none;"></div>
                      <div class="end-match-btn-row">
                        <button type="button" class="btn-arcade-primary" data-action="rematch">Rematch &raquo;</button>
                        <button type="button" class="btn-arcade-secondary" data-action="exit-to-lobby">Back to Lobby</button>
                        <button type="button" class="btn-arcade-secondary end-btn-gg" data-action="say-gg">Say GG!</button>
                      </div>
                    </div>
                  </div>
                </div>
              </div>
            </div>
            "##,
            gw = GAME_WIDTH,
            gh = GAME_HEIGHT,
        ));

        self.match_canvas = self
            .doc
            .get_element_by_id("match-arena-canvas")
            .and_then(|e| e.dyn_into::<HtmlCanvasElement>().ok());
        self.build_match_roster_dom();
        self.update_match_roster_dom();
    }

    pub(super) fn build_match_roster_dom(&mut self) {
        self.roster_dom.clear();
        let (Some(ref game), Some(container)) =
            (&self.active_match, self.doc.get_element_by_id("ingame-sidebar"))
        else {
            return;
        };
        container.set_inner_html("");

        for p in &game.players {
            let Ok(card) = self.doc.create_element("div") else {
                continue;
            };
            card.set_class_name("classic-roster-card");
            // Deep rich suit fill matching the original Java Applet screenshot (posion blue / 3DU4RDO crimson)
            let _ = card.set_attribute("style", &format!("background:{};", p.suit.shaded_bg(0.62)));

            let make_meter = |key: &str| -> String {
                let mut segs = String::new();
                for lvl in (1..=MAX_BOMBS).rev() {
                    segs.push_str(&format!(
                        r#"<div class="meter-seg" data-meter="{key}" data-level="{lvl}"></div>"#
                    ));
                }
                format!(
                    r#"<div class="meter-col"><div class="meter-bars">{segs}</div><canvas class="meter-icon-canvas" data-icon="{key}" width="16" height="16"></canvas></div>"#
                )
            };

            card.set_inner_html(&format!(
                r#"<div class="classic-name-bar">{name}</div>
                   <div class="classic-card-inner">
                     <canvas class="classic-face-canvas" width="58" height="78"></canvas>
                     <div class="classic-meters">{b}{l}{h}</div>
                   </div>"#,
                name = escape_html(&p.name),
                b = make_meter("bomb"),
                l = make_meter("lightning"),
                h = make_meter("heart"),
            ));

            let Some(av_canvas) = card
                .query_selector(".classic-face-canvas")
                .ok()
                .flatten()
                .and_then(|el| el.dyn_into::<HtmlCanvasElement>().ok())
            else {
                continue;
            };
            self.atlas.render_face(&self.doc, &p.face, &av_canvas, false);

            if let Ok(icons) = card.query_selector_all(".meter-icon-canvas") {
                for i in 0..icons.length() {
                    if let Some(el) = icons.item(i).and_then(|n| n.dyn_into::<HtmlCanvasElement>().ok()) {
                        let key = el.get_attribute("data-icon").unwrap_or_default();
                        let src = match key.as_str() {
                            "bomb" => &self.atlas.mini_bomb,
                            "lightning" => &self.atlas.mini_lightning,
                            _ => &self.atlas.mini_heart,
                        };
                        draw_canvas_centered(&el, src);
                    }
                }
            }

            let _ = container.append_child(&card);
            self.roster_dom.push(RosterItemDom {
                player_id: p.id,
                card,
                avatar_canvas: av_canvas,
                was_alive: true,
            });
        }
    }

    pub(super) fn update_match_roster_dom(&mut self) {
        let Some(ref game) = self.active_match else { return };
        for item in &mut self.roster_dom {
            let Some(p) = game.players.iter().find(|pl| pl.id == item.player_id) else {
                continue;
            };
            if !p.alive && item.was_alive {
                item.was_alive = false;
                let _ = item.card.class_list().add_1("dead");
                self.atlas.render_face(&self.doc, &p.face, &item.avatar_canvas, true);
            }
            if let Ok(segs) = item.card.query_selector_all(".meter-seg") {
                for i in 0..segs.length() {
                    if let Some(seg) = segs.item(i).and_then(|n| n.dyn_into::<Element>().ok()) {
                        let key = seg.get_attribute("data-meter").unwrap_or_default();
                        let lvl: u8 = seg
                            .get_attribute("data-level")
                            .and_then(|v| v.parse().ok())
                            .unwrap_or(0);
                        let val = if !p.alive {
                            0
                        } else {
                            match key.as_str() {
                                "bomb" => p.max_bombs,
                                "lightning" => p.bomb_range,
                                _ => p.lives,
                            }
                        };
                        let _ = seg.class_list().toggle_with_force("filled", lvl <= val);
                    }
                }
            }
        }
    }

    // -------------------------------------------------------------------------
    // SCREEN 7: [CUSTOM FEATURE] SETTINGS & CONTROLS (CONTROLLERS + HOTKEYS)
    // -------------------------------------------------------------------------
    pub(super) fn render_settings_screen(&mut self, body: &Element) {
        let cfg = &self.profile.controls;
        let gp = &cfg.gamepad;

        let rebind_banner = match &self.rebind_target {
            Some(RebindTarget::Keyboard(_)) => {
                r#"<div class="rebind-banner"><strong>Listening for keyboard key...</strong> Press any key to bind, or press <strong>ESC</strong> to cancel.</div>"#
            }
            Some(RebindTarget::Gamepad(_)) => {
                r#"<div class="rebind-banner"><strong>Listening for controller button...</strong> Press any button on any connected controller, or press <strong>ESC</strong> to cancel.</div>"#
            }
            None => "",
        };

        let key_btn = |slot: &str, code: &str| -> String {
            let active = matches!(&self.rebind_target, Some(RebindTarget::Keyboard(s)) if s == slot);
            let cls = if active { "hotkey-btn listening" } else { "hotkey-btn" };
            let lbl = if active {
                "Press key...".to_string()
            } else {
                format_key_code(code)
            };
            format!(
                r#"<button type="button" class="{cls}" data-action="rebind-key" data-val="{slot}">{}</button>"#,
                escape_html(&lbl)
            )
        };

        let pad_btn = |slot: &str, btn_idx: u16| -> String {
            let active = matches!(&self.rebind_target, Some(RebindTarget::Gamepad(s)) if s == slot);
            let cls = if active { "hotkey-btn listening" } else { "hotkey-btn" };
            let lbl = if active {
                "Press button...".to_string()
            } else {
                format_gamepad_button(btn_idx)
            };
            format!(
                r#"<button type="button" class="{cls}" data-action="rebind-pad" data-val="{slot}">{}</button>"#,
                escape_html(&lbl)
            )
        };

        let pad_rows_html = self.render_detected_controllers_html();
        let pad_count = self.input.connected_pads.len();
        let pad_count_lbl = if pad_count == 0 {
            "0 connected".to_string()
        } else if pad_count == 1 {
            "1 controller connected".to_string()
        } else {
            format!("{pad_count} controllers connected")
        };

        body.set_inner_html(&format!(
            r##"
            <div class="applet-subscreen">
              <div class="applet-toolbar">
                <h2>Settings &amp; Controls <span class="custom-tag">CUSTOM</span></h2>
                <div style="display:flex; gap:6px; flex-wrap:wrap;">
                  <button type="button" class="btn-mini" data-action="settings-reset-all">Reset All Defaults</button>
                  <button type="button" class="btn-mini" data-action="nav" data-val="lobby">Match Lobby</button>
                  <button type="button" class="btn-mini" data-action="nav" data-val="title">&laquo; Title Screen</button>
                </div>
              </div>

              {rebind_banner}

              <div class="settings-grid">
                <div class="settings-col">
                  <div class="applet-panel">
                    <div class="applet-panel-head">
                      <span>Connected Controllers</span>
                      <span class="head-sub" id="settings-pad-count">{pad_count_lbl}</span>
                    </div>
                    <div class="applet-panel-body">
                      <div class="pad-list" id="settings-pads-list">{pad_rows_html}</div>
                      <div class="pad-options-row">
                        <label class="pad-opt-check">
                          <input type="checkbox" data-action="settings-toggle-stick" {stick_chk} />
                          <span>Use Left Analog Stick</span>
                        </label>
                        <div class="pad-deadzone-box">
                          <span>Deadzone: <strong>{dz}%</strong></span>
                          <button type="button" class="btn-mini" data-action="settings-deadzone" data-val="-5" title="Decrease Deadzone">-</button>
                          <button type="button" class="btn-mini" data-action="settings-deadzone" data-val="5" title="Increase Deadzone">+</button>
                        </div>
                      </div>
                    </div>
                  </div>

                  <div class="applet-panel">
                    <div class="applet-panel-head">
                      <span>Controller Bindings</span>
                      <button type="button" class="btn-mini" data-action="settings-reset-pad" style="padding:0 6px; font-size:10px;">Reset Pad</button>
                    </div>
                    <div class="applet-panel-body">
                      <div class="hotkey-grid-2">
                        <div class="hotkey-item"><span>Plant Bomb</span>{gp_bomb}</div>
                        <div class="hotkey-item"><span>Alt Bomb</span>{gp_alt_bomb}</div>
                        <div class="hotkey-item"><span>Pause Match</span>{gp_pause}</div>
                        <div class="hotkey-item"><span>Quick Taunt</span>{gp_taunt}</div>
                        <div class="hotkey-item"><span>D-Pad Up</span>{gp_up}</div>
                        <div class="hotkey-item"><span>D-Pad Down</span>{gp_down}</div>
                        <div class="hotkey-item"><span>D-Pad Left</span>{gp_left}</div>
                        <div class="hotkey-item"><span>D-Pad Right</span>{gp_right}</div>
                      </div>
                      <p class="settings-hint">Click any slot, then press a controller button to rebind.</p>
                    </div>
                  </div>
                </div>

                <div class="settings-col">
                  <div class="applet-panel">
                    <div class="applet-panel-head">
                      <span>Keyboard Hotkeys</span>
                      <button type="button" class="btn-mini" data-action="settings-reset-keys" style="padding:0 6px; font-size:10px;">Reset Keys</button>
                    </div>
                    <div class="applet-panel-body">
                      <table class="hotkey-table">
                        <thead>
                          <tr>
                            <th>Action</th>
                            <th>P1 Primary</th>
                            <th>P2 / P1 Alt</th>
                          </tr>
                        </thead>
                        <tbody>
                          <tr><td>Move Up</td><td>{p1_up}</td><td>{p2_up}</td></tr>
                          <tr><td>Move Down</td><td>{p1_down}</td><td>{p2_down}</td></tr>
                          <tr><td>Move Left</td><td>{p1_left}</td><td>{p2_left}</td></tr>
                          <tr><td>Move Right</td><td>{p1_right}</td><td>{p2_right}</td></tr>
                          <tr><td>Plant Bomb</td><td>{p1_bomb}</td><td>{p2_bomb}</td></tr>
                        </tbody>
                      </table>
                      <p class="settings-hint">Solo: both columns work. Local 2P: P1 uses left, P2 uses right.</p>
                    </div>
                  </div>

                  <div class="applet-panel">
                    <div class="applet-panel-head">
                      <span>Utility, Audio &amp; Display</span>
                    </div>
                    <div class="applet-panel-body">
                      <div class="hotkey-grid-2">
                        <div class="hotkey-item"><span>In-Game Chat</span>{k_chat}</div>
                        <div class="hotkey-item"><span>Pause Match</span>{k_pause}</div>
                        <div class="hotkey-item"><span>Mute SFX</span>{k_mute}</div>
                        <div class="hotkey-item"><span>Retro Audio</span>
                          <button type="button" class="hotkey-btn" data-action="toggle-sfx">{sfx_state}</button>
                        </div>
                        <div class="hotkey-item"><span>Screen Shake</span>
                          <button type="button" class="hotkey-btn" data-action="toggle-shake">{shake_state}</button>
                        </div>
                        <div class="hotkey-item"><span>Taunt 1 ({t0_txt})</span>{k_t0}</div>
                        <div class="hotkey-item"><span>Taunt 2 ({t1_txt})</span>{k_t1}</div>
                        <div class="hotkey-item"><span>Taunt 3 ({t2_txt})</span>{k_t2}</div>
                        <div class="hotkey-item"><span>Taunt 4 ({t3_txt})</span>{k_t3}</div>
                      </div>
                    </div>
                  </div>
                </div>
              </div>
            </div>
            "##,
            rebind_banner = rebind_banner,
            pad_count_lbl = escape_html(&pad_count_lbl),
            pad_rows_html = pad_rows_html,
            stick_chk = if gp.use_left_stick { "checked" } else { "" },
            dz = gp.deadzone_pct,
            gp_bomb = pad_btn("gp_bomb", gp.bomb_btn),
            gp_alt_bomb = pad_btn("gp_alt_bomb", gp.alt_bomb_btn),
            gp_pause = pad_btn("gp_pause", gp.pause_btn),
            gp_taunt = pad_btn("gp_taunt", gp.taunt_btn),
            gp_up = pad_btn("gp_up", gp.dpad_up),
            gp_down = pad_btn("gp_down", gp.dpad_down),
            gp_left = pad_btn("gp_left", gp.dpad_left),
            gp_right = pad_btn("gp_right", gp.dpad_right),
            p1_up = key_btn("p1_up", &cfg.p1.up),
            p1_down = key_btn("p1_down", &cfg.p1.down),
            p1_left = key_btn("p1_left", &cfg.p1.left),
            p1_right = key_btn("p1_right", &cfg.p1.right),
            p1_bomb = key_btn("p1_bomb", &cfg.p1.bomb),
            p2_up = key_btn("p2_up", &cfg.p2.up),
            p2_down = key_btn("p2_down", &cfg.p2.down),
            p2_left = key_btn("p2_left", &cfg.p2.left),
            p2_right = key_btn("p2_right", &cfg.p2.right),
            p2_bomb = key_btn("p2_bomb", &cfg.p2.bomb),
            k_chat = key_btn("chat", &cfg.chat),
            k_pause = key_btn("pause", &cfg.pause),
            k_mute = key_btn("mute", &cfg.mute),
            sfx_state = if self.sound.enabled { "SFX: ON" } else { "SFX: OFF" },
            shake_state = if self.profile.screen_shake { "ON" } else { "OFF (Classic)" },
            t0_txt = QUICK_TAUNTS[0],
            t1_txt = QUICK_TAUNTS[1],
            t2_txt = QUICK_TAUNTS[2],
            t3_txt = QUICK_TAUNTS[3],
            k_t0 = key_btn("taunt_0", &cfg.taunts[0]),
            k_t1 = key_btn("taunt_1", &cfg.taunts[1]),
            k_t2 = key_btn("taunt_2", &cfg.taunts[2]),
            k_t3 = key_btn("taunt_3", &cfg.taunts[3]),
        ));
    }

    pub(super) fn render_detected_controllers_html(&self) -> String {
        if self.input.connected_pads.is_empty() {
            return r##"<div class="pad-empty-box"><strong>No controllers detected.</strong><br/>Connect any USB/Bluetooth gamepad and <strong>press any button</strong> to wake detection.</div>"##.to_string();
        }
        let gp = &self.profile.controls.gamepad;
        let mut html = String::new();
        for pad in &self.input.connected_pads {
            let is_p1 = gp.p1_pad == Some(pad.index);
            let is_p2 = gp.p2_pad == Some(pad.index);
            let is_auto = !is_p1 && !is_p2;
            let live_dir = match pad.direction(gp) {
                Some(Direction::Up) => "Dir: ↑",
                Some(Direction::Down) => "Dir: ↓",
                Some(Direction::Left) => "Dir: ←",
                Some(Direction::Right) => "Dir: →",
                None => "Dir: ·",
            };
            let active_btns = pad.active_buttons();
            let btns_lbl = if active_btns.is_empty() {
                "Idle".to_string()
            } else {
                active_btns
                    .iter()
                    .take(4)
                    .map(|b| format!("B{b}"))
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            let mapping_lbl = if pad.mapping.is_empty() {
                "generic"
            } else {
                pad.mapping.as_str()
            };
            html.push_str(&format!(
                r##"
                <div class="pad-card">
                  <div class="pad-card-top">
                    <span class="pad-card-name"><strong>#{slot}</strong> {name}</span>
                    <span class="pad-map-tag">{mapping} · {nb}B/{na}A</span>
                  </div>
                  <div class="pad-card-bottom">
                    <span class="pad-live-readout">{live_dir} | {btns_lbl}</span>
                    <div class="pad-assign-group">
                      <button type="button" class="btn-mini {c_auto}" data-action="settings-pad-assign" data-val="{idx}:auto">Auto</button>
                      <button type="button" class="btn-mini {c_p1}" data-action="settings-pad-assign" data-val="{idx}:p1">P1</button>
                      <button type="button" class="btn-mini {c_p2}" data-action="settings-pad-assign" data-val="{idx}:p2">P2</button>
                    </div>
                  </div>
                </div>
                "##,
                slot = pad.index + 1,
                name = escape_html(&pad.short_name()),
                mapping = escape_html(mapping_lbl),
                nb = pad.buttons_pressed.len(),
                na = pad.axes.len(),
                live_dir = live_dir,
                btns_lbl = escape_html(&btns_lbl),
                idx = pad.index,
                c_auto = if is_auto { "selected" } else { "" },
                c_p1 = if is_p1 { "selected" } else { "" },
                c_p2 = if is_p2 { "selected" } else { "" },
            ));
        }
        html
    }

    /// Lightweight live update for the Settings controller tester list (avoids full screen re-renders).
    pub(super) fn refresh_settings_controllers_dom(&self) {
        if let Some(el) = self.doc.get_element_by_id("settings-pads-list") {
            el.set_inner_html(&self.render_detected_controllers_html());
        }
        if let Some(cnt) = self.doc.get_element_by_id("settings-pad-count") {
            let n = self.input.connected_pads.len();
            let lbl = if n == 0 {
                "0 connected".to_string()
            } else if n == 1 {
                "1 controller connected".to_string()
            } else {
                format!("{n} controllers connected")
            };
            cnt.set_text_content(Some(&lbl));
        }
    }
}
