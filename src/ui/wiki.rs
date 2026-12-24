//! ============================================================================
//! [CUSTOM FEATURE] Internal Teslatron Wiki — History, Lore, Specs & Credits
//! ============================================================================
//! Retro Windows XP / Encarta-style in-game encyclopedia preserving everything
//! known about the original early-2000s Ninja Games / GlobalFun Java Applet,
//! its creators, technical architecture, famous quirks, and this restoration.

use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlCanvasElement};

use crate::config::{
    BOMB_FUSE, FACE_COUNT, GRID_H, GRID_W, MAX_BOMBS, MAX_LIVES, MAX_RANGE, MAX_SPEED_LVL,
    RANK_TIERS,
};
use crate::maps::MapId;
use crate::renderer::ArenaRenderer;

use super::dom::escape_html;
use super::state::WikiSection;
use super::App;

impl App {
    /// [CUSTOM FEATURE] Renders the internal Teslatron Wiki & Historical Archive screen.
    pub(super) fn render_wiki_screen(&mut self, body: &Element) {
        let mut nav_html = String::new();
        for (idx, sec) in WikiSection::ALL.iter().enumerate() {
            let active = if *sec == self.wiki_section {
                "selected"
            } else {
                ""
            };
            nav_html.push_str(&format!(
                r#"<button type="button" class="wiki-tab-btn {active}" data-action="wiki-tab" data-val="{slug}"><span class="wiki-tab-num">{num}.</span><span>{title}</span></button>"#,
                active = active,
                slug = sec.slug(),
                num = idx + 1,
                title = sec.title(),
            ));
        }

        let article_html = match self.wiki_section {
            WikiSection::Overview => Self::wiki_overview_html(),
            WikiSection::ClassicVsModern => Self::wiki_classic_vs_modern_html(),
            WikiSection::Creators => Self::wiki_creators_html(),
            WikiSection::Specs => Self::wiki_specs_html(),
            WikiSection::MapsRanks => Self::wiki_maps_and_ranks_html(),
            WikiSection::Trivia => Self::wiki_trivia_html(),
        };

        body.set_inner_html(&format!(
            r##"
            <div class="applet-subscreen">
              <div class="applet-toolbar">
                <h2>Teslatron Wiki <span class="custom-tag">CUSTOM</span></h2>
                <div style="display:flex; gap:6px; flex-wrap:wrap;">
                  <button type="button" class="btn-mini" data-action="nav" data-val="lobby">Play Arena &raquo;</button>
                  <button type="button" class="btn-mini" data-action="nav" data-val="title">&laquo; Title Screen</button>
                </div>
              </div>

              <div class="wiki-layout">
                <aside class="applet-panel wiki-sidebar">
                  <div class="applet-panel-head"><span>Contents</span></div>
                  <div class="wiki-sidebar-body">
                    <div class="wiki-nav-list">{nav_html}</div>
                    <div class="wiki-sidebar-note">
                      <img src="./assets/images/ninja-games.gif" alt="Ninja Games" class="wiki-ninja-badge" />
                      <div><strong>Non-Profit Archive</strong></div>
                    </div>
                  </div>
                </aside>

                <article class="applet-panel wiki-article-panel">
                  <div class="applet-panel-head">
                    <span>{sec_title}</span>
                    <span class="head-sub">Est. 2000</span>
                  </div>
                  <div class="wiki-article-scroll">
                    {article_html}
                  </div>
                </article>
              </div>
            </div>
            "##,
            nav_html = nav_html,
            sec_title = self.wiki_section.title(),
            article_html = article_html,
        ));

        // Paint live mini-map canvases when viewing the Arenas & Ranks chapter
        if self.wiki_section == WikiSection::MapsRanks {
            for m in MapId::ALL {
                let cid = format!("wiki-map-{}", m.slug());
                if let Some(c) = self
                    .doc
                    .get_element_by_id(&cid)
                    .and_then(|e| e.dyn_into::<HtmlCanvasElement>().ok())
                {
                    ArenaRenderer::render_map_preview(&c, m, &self.atlas);
                }
            }
        }
    }

    fn wiki_overview_html() -> String {
        r##"
        <div class="wiki-overview-split">
          <div class="wiki-prose">
            <h3>Premise &amp; Theme</h3>
            <p>
              <strong>Teslatron</strong> is an early-2000s multiplayer arena bomber set in riveted high-voltage test
              chambers. Two to five cartoon-faced pilots in painted dome-helmet <strong>Tesla suits</strong> blast
              breakable blue energy cubes, collect power-ups, chain-detonate lightning corridors, and trade mid-match
              banter via comic speech bubbles until one survivor remains.
            </p>

            <h3>Historical Timeline</h3>
            <table class="wiki-table">
              <thead>
                <tr><th>Era</th><th>Milestone</th></tr>
              </thead>
              <tbody>
                <tr>
                  <td><strong>~2000&ndash;2002</strong></td>
                  <td>Created by <strong>Ninja Games</strong> in Gothenburg, Sweden as a lightweight browser Java Applet.</td>
                </tr>
                <tr>
                  <td><strong>2002&ndash;2010</strong></td>
                  <td>Hosted on <strong>GlobalFun</strong> (<code>globalfun.com</code>), drawing competitive multiplayer rooms chasing the <strong>Tesla God</strong> crown across 20-minute marathons.</td>
                </tr>
                <tr>
                  <td><strong>~2012</strong></td>
                  <td>NPAPI Java Applets faded out and GlobalFun shut down its web portal, leaving Teslatron offline for over a decade.</td>
                </tr>
                <tr>
                  <td><strong>2026</strong></td>
                  <td>Community revivals — including <code>teslatron.se</code> and this non-profit restoration — brought Teslatron back to modern browsers with zero plugins.</td>
                </tr>
              </tbody>
            </table>

            <div class="wiki-callout">
              <strong>Why Java Applets?</strong> Before HTML5 Canvas or WebSockets existed, Java Applets were the only
              way to run real-time multiplayer inside Internet Explorer on Windows 98/XP — giving the original its iconic
              <em>&ldquo;Java Applet Window&rdquo;</em> status bar and coffee-cup window icon.
            </div>
          </div>

          <aside class="wiki-infobox">
            <div class="wiki-infobox-head">Teslatron</div>
            <div class="wiki-infobox-media">
              <img src="./assets/images/classic-logo.svg" alt="Teslatron Logo" class="wiki-infobox-logo" />
              <img src="./assets/images/teslatron-original.png" alt="Classic Teslatron Promo Art" class="wiki-infobox-art" />
            </div>
            <table class="wiki-infobox-table">
              <tbody>
                <tr><th>Developer</th><td>Ninja Games (Gothenburg, Sweden)</td></tr>
                <tr><th>Creators</th><td>Maciek Drejak &amp; Jesper &ldquo;Duffe&rdquo; Skoog</td></tr>
                <tr><th>Original Host</th><td>GlobalFun (<code>globalfun.com</code>)</td></tr>
                <tr><th>Original Era</th><td>~2000&ndash;2012</td></tr>
                <tr><th>Original Tech</th><td>Java Applet (Windows XP)</td></tr>
                <tr><th>Genre</th><td>Multiplayer Arena Bomber</td></tr>
                <tr><th>Players</th><td>2&ndash;5 per room</td></tr>
                <tr><th>Arena Grid</th><td>13 &times; 11 tiles (33px native)</td></tr>
                <tr><th>Arenas</th><td>4 Classic + 4 Modern [CUSTOM]</td></tr>
                <tr><th>Top Rank</th><td>Tesla God</td></tr>
                <tr><th>Face Combos</th><td>35,937 (33 &times; 33 &times; 33)</td></tr>
              </tbody>
            </table>
          </aside>
        </div>
        "##
        .to_string()
    }

    fn wiki_classic_vs_modern_html() -> String {
        r##"
        <div class="wiki-prose">
          <h3>Classic (2002) vs. Modern Restoration</h3>
          <p>
            Every feature is separated between the original 2002 core and clearly tagged <code>[CUSTOM]</code> additions.
          </p>

          <table class="wiki-table">
            <thead>
              <tr>
                <th style="width:17%;">Area</th>
                <th style="width:41%;"><span class="era-tag classic">CLASSIC</span> 2002 Core</th>
                <th style="width:42%;"><span class="era-tag modern">MODERN</span> <span class="custom-tag">CUSTOM</span> Additions</th>
              </tr>
            </thead>
            <tbody>
              <tr>
                <td><strong>Arenas</strong></td>
                <td>4 original maps: <strong>Standard</strong>, <strong>One Passage</strong>, <strong>Walls</strong>, <strong>Hearts</strong>.</td>
                <td>4 symmetrical maps: <strong>Crossfire</strong>, <strong>Citadel</strong>, <strong>Volt Spiral</strong>, <strong>Power Vault</strong> + Lobby <strong>Map Voting</strong>.</td>
              </tr>
              <tr>
                <td><strong>Combat</strong></td>
                <td>3-heart survival (max 7), 4 power-ups, chain-detonating beams, <strong>20:00</strong> timer, Sudden Death walls, and the <strong>Half-Tile Glitch</strong>.</td>
                <td>Optional Lobby mutators: <strong>Bomb Kick</strong>, <strong>2&times; Loot</strong>, <strong>Mega Start</strong>, <strong>4:00 Arcade</strong> timer, and <strong>Spectator Speed</strong> (<code>1&times;/2&times;/4&times;</code>).</td>
              </tr>
              <tr>
                <td><strong>Social</strong></td>
                <td><code>ENTER</code> comic speech bubbles and the climb to <strong>Tesla God</strong>.</td>
                <td><strong>Callouts</strong> toggle: <code>1&ndash;4</code> Quick Taunts, bot banter, First Blood / Multi-KO banners, and Post-Match Awards.</td>
              </tr>
              <tr>
                <td><strong>Players &amp; AI</strong></td>
                <td>2&ndash;5 players with colored left-sidebar roster cards and live stat bars.</td>
                <td><strong>4 Bot AI Tiers</strong> (<em>Lv.1 Easy</em>&ndash;<em>Lv.4 Master</em>), per-bot customization, and <strong>Local 2P</strong>.</td>
              </tr>
              <tr>
                <td><strong>Controls</strong></td>
                <td>Arrow Keys, Spacebar bomb, Enter chat.</td>
                <td><strong>WASD + Arrows</strong>, universal browser <strong>Gamepad</strong> support, and remappable hotkeys in <strong>Settings</strong>.</td>
              </tr>
              <tr>
                <td><strong>Visuals &amp; Audio</strong></td>
                <td>Original pixel sprites, 35,937-combo face slicer, RGB suit paint, and Windows XP Luna Applet chrome.</td>
                <td><strong>Face Glass</strong> tinting, Title Hall of Fame &amp; live demo, XP Taskbar, synthesized Web Audio SFX, and this Wiki.</td>
              </tr>
            </tbody>
          </table>

          <div class="wiki-callout">
            <strong>Pure 2002 Mode:</strong> Click <strong>Pure 2002</strong> in the Lobby to disable all custom rules and
            restrict random/bot map voting to the 4 original arenas.
          </div>
        </div>
        "##
        .to_string()
    }

    fn wiki_creators_html() -> String {
        r##"
        <div class="wiki-prose">
          <h3>Creators, Credits &amp; License</h3>

          <div class="wiki-credits-grid">
            <div class="wiki-credit-card">
              <div class="wiki-credit-head">
                <strong>Maciek Drejak</strong>
                <span class="era-tag classic">CREATOR</span>
              </div>
              <p>
                Gothenburg programmer who created <strong>Teslatron</strong>, <strong>Rollerboy</strong>, and
                <strong>Rollerboy 2: Princess in Rollerland</strong> under Ninja Games / MD Labs.
              </p>
              <p>
                <strong>Later work:</strong> Founded <strong>Northcube</strong> (2008), inventing <strong>Sleep Cycle</strong>
                (Nasdaq Stockholm IPO as Sleep Cycle AB, 2021), and later co-founded <strong>Everdrone</strong> as CTO
                to fly autonomous emergency defibrillator drones.
              </p>
            </div>

            <div class="wiki-credit-card">
              <div class="wiki-credit-head">
                <strong>Jesper &ldquo;Duffe&rdquo; Skoog</strong>
                <span class="era-tag classic">CO-CREATOR</span>
              </div>
              <p>
                Co-creator credited during the original Ninja Games era, shaping Teslatron&rsquo;s bold-outlined pixel
                art, 2.5D block bevels, cartoon 3-slice portraits, and fast multiplayer feel.
              </p>
            </div>

            <div class="wiki-credit-card">
              <div class="wiki-credit-head">
                <strong>Ninja Games &amp; GlobalFun</strong>
                <span class="era-tag classic">STUDIO &amp; PORTAL</span>
              </div>
              <p>
                <strong>Ninja Games</strong> developed the original Swedish Java Applets; <strong>GlobalFun AB</strong>
                hosted the international lobbies, chatrooms, and competitive leaderboards until ~2012.
              </p>
            </div>

            <div class="wiki-credit-card">
              <div class="wiki-credit-head">
                <strong>Community &amp; Preservation</strong>
                <span class="era-tag modern">TRIBUTE</span>
              </div>
              <p>
                Thanks to veteran players on <code>r/AskGames</code>, <code>r/sweden</code>, and <code>r/retrogaming</code>
                who preserved sprites, screenshots, and rank history, and community revivals like <code>teslatron.se</code>.
              </p>
            </div>
          </div>

          <div class="wiki-callout">
            <strong>License:</strong> Source code is released under the <strong>MIT License</strong> (<code>IcyDev-rA/teslatron</code>).
            Original sprites and logos remain the property of <strong>Ninja Games</strong> (Maciek Drejak &amp; Jesper Skoog)
            and are included strictly for non-profit preservation.
          </div>
        </div>
        "##
        .to_string()
    }

    fn wiki_specs_html() -> String {
        let face_combos = (FACE_COUNT as u32) * (FACE_COUNT as u32) * (FACE_COUNT as u32);
        format!(
            r##"
        <div class="wiki-prose">
          <h3>Mechanics &amp; Technical Specs</h3>

          <table class="wiki-table">
            <thead>
              <tr><th>System</th><th>Specification</th></tr>
            </thead>
            <tbody>
              <tr>
                <td><strong>Arena Grid</strong></td>
                <td><strong>{gw} &times; {gh} tiles</strong> (33&times;33 px native sprites scaled 2&times; to <code>858&times;726</code> with crisp nearest-neighbor rendering).</td>
              </tr>
              <tr>
                <td><strong>Hearts &amp; Damage</strong></td>
                <td>Start with <strong>3 Hearts</strong> (max <strong>{max_l}</strong>). Blast hits trigger an electric zap stun and a shrinking HUD heart pop; follow-up blasts can hit again while stunned and reset the stun.</td>
              </tr>
              <tr>
                <td><strong>Tesla Bombs</strong></td>
                <td>{fuse:.1}s fuse detonating in a 4-way cross. Beams stop at steel walls, break blue cubes, destroy exposed items, and instantly chain-detonate other bombs.</td>
              </tr>
              <tr>
                <td><strong>Power-Ups</strong></td>
                <td>
                  <strong>Bomb</strong> (max {max_b}) &middot;
                  <strong>Lightning</strong> (range {max_r}) &middot;
                  <strong>Boot</strong> (speed {max_s}) &middot;
                  <strong>Heart</strong> (+1 life).
                </td>
              </tr>
              <tr>
                <td><strong>Face Slicer</strong></td>
                <td>{fc} original <code>anskten2.gif</code> portraits split into Top / Middle / Bottom slices = <strong>{combos}</strong> combinations.</td>
              </tr>
              <tr>
                <td><strong>Suit &amp; Face Glass</strong></td>
                <td>2-tone perceptual RGB suit recoloring plus custom <strong>Face Glass</strong> tinting <span class="custom-tag">CUSTOM</span>, preserving black outlines and white specular highlights.</td>
              </tr>
              <tr>
                <td><strong>Speech Bubbles</strong></td>
                <td>Press <code>ENTER</code> mid-match to pop a white comic speech bubble above your robot.</td>
              </tr>
            </tbody>
          </table>

          <div class="wiki-callout">
            <strong>Audio:</strong> Since the original Java <code>.au/.wav</code> files were lost, 13 retro SFX
            (bombs, blasts, power-ups, countdown, Sudden Death, damage, KOs, chat, victory) are synthesized via Web Audio.
          </div>
        </div>
        "##,
            gw = GRID_W,
            gh = GRID_H,
            fuse = BOMB_FUSE,
            max_b = MAX_BOMBS,
            max_r = MAX_RANGE,
            max_s = MAX_SPEED_LVL,
            max_l = MAX_LIVES,
            fc = FACE_COUNT,
            combos = face_combos,
        )
    }

    fn wiki_maps_and_ranks_html() -> String {
        let render_cards = |maps: &[MapId]| -> String {
            maps.iter()
                .map(|m| {
                    format!(
                        r##"<div class="wiki-map-card"><canvas id="wiki-map-{slug}" width="130" height="110" class="wiki-map-canvas"></canvas><div><strong>{name}</strong></div><div class="wiki-map-desc">{desc}</div></div>"##,
                        slug = m.slug(),
                        name = escape_html(m.name()),
                        desc = escape_html(m.description()),
                    )
                })
                .collect()
        };
        let classic_cards = render_cards(&MapId::CLASSIC);
        let modern_cards = render_cards(&MapId::MODERN);

        let mut ranks_rows = String::new();
        for tier in RANK_TIERS {
            ranks_rows.push_str(&format!(
                r##"<tr><td><span class="rank-pill" style="background:{col};">{title}</span></td><td><strong>{pts}+ pts</strong></td></tr>"##,
                col = tier.color,
                title = escape_html(tier.title),
                pts = tier.min_rating,
            ));
        }

        format!(
            r##"
        <div class="wiki-prose">
          <h3>Classic Arenas <span class="era-tag classic">CLASSIC</span></h3>
          <div class="wiki-map-grid">{classic_cards}</div>

          <h3 style="margin-top:10px;">Modern Arenas <span class="era-tag modern">MODERN</span> <span class="custom-tag">CUSTOM</span></h3>
          <div class="wiki-map-grid">{modern_cards}</div>

          <h3 style="margin-top:10px;">Arena Rating Ladder</h3>
          <table class="wiki-table wiki-ranks-table">
            <thead><tr><th>Rank Title</th><th>Minimum Rating</th></tr></thead>
            <tbody>{ranks_rows}</tbody>
          </table>
        </div>
        "##,
            classic_cards = classic_cards,
            modern_cards = modern_cards,
            ranks_rows = ranks_rows,
        )
    }

    fn wiki_trivia_html() -> String {
        r##"
        <div class="wiki-prose">
          <h3>The &ldquo;Half-Tile Block Walk&rdquo; Glitch</h3>
          <p>
            Standing slightly offset (<strong>half-tile</strong>) and holding walk into a block stopped you on your own
            screen, while client/server prediction desync made <strong>opponents see you walk straight past it</strong> —
            snapping you back to the starting tile the instant you released the key or took damage.
          </p>
          <div class="wiki-callout">
            <strong>In-Game Phantom:</strong> Trigger the glitch in a match to see a faint ghost phantom showing where
            remote players and bots perceive your robot.
          </div>

          <h3>Community Lore</h3>
          <ul class="wiki-list">
            <li>
              <strong>20:00 Marathons:</strong> Classic GlobalFun rooms often ran 20-minute timers filled with mid-match
              speech-bubble banter and long wars of attrition.
            </li>
            <li>
              <strong>Remembered Legends:</strong> Former top pilots recalled in community threads include
              <em>Domina</em>, <em>Chuska</em>, <em>Royce Da</em>, and <em>Di Di</em>.
            </li>
            <li>
              <strong>Sudden Death Spiral:</strong> In the final 30 seconds, steel walls close clockwise into a frantic
              3&times;3 center showdown (crushed bombs refund cleanly to your inventory).
            </li>
            <li>
              <strong>Corridor Chain-Snipes:</strong> Veterans lined up multi-bomb relays down open lanes to snipe rivals
              from across the arena before they could react.
            </li>
          </ul>
        </div>
        "##
        .to_string()
    }
}
