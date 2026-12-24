//! ============================================================================
//! [CUSTOM FEATURE] Internal Teslatron Wiki — History, Lore, Specs & Credits
//! ============================================================================
//! Retro Windows XP / Encarta-style in-game encyclopedia preserving everything
//! known about the original early-2000s Ninja Games / GlobalFun Java Applet,
//! its creators, technical architecture, famous quirks, and this restoration.

use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlCanvasElement};

use crate::config::{FACE_COUNT, GRID_H, GRID_W, MAX_BOMBS, MAX_RANGE, MAX_SPEED_LVL, RANK_TIERS};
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
            WikiSection::Creators => Self::wiki_creators_html(),
            WikiSection::Specs => Self::wiki_specs_html(),
            WikiSection::MapsRanks => Self::wiki_maps_and_ranks_html(),
            WikiSection::Trivia => Self::wiki_trivia_html(),
            WikiSection::Restoration => Self::wiki_restoration_html(),
        };

        body.set_inner_html(&format!(
            r##"
            <div class="applet-subscreen">
              <div class="applet-toolbar">
                <h2>Teslatron Wiki &amp; Historical Archive <span class="custom-tag">CUSTOM</span></h2>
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
                      <div><strong>Preservation Archive</strong></div>
                      <div>Non-profit tribute to the early-2000s Swedish Java Applet classic.</div>
                    </div>
                  </div>
                </aside>

                <article class="applet-panel wiki-article-panel">
                  <div class="applet-panel-head">
                    <span>{sec_title}</span>
                    <span class="head-sub">Teslatron Encyclopedia · Est. 2000</span>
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
            <h3>What Was Teslatron?</h3>
            <p>
              <strong>Teslatron</strong> is a fast-paced early-2000s browser multiplayer arena bomber created by
              the independent Swedish studio <strong>Ninja Games</strong> in <strong>Gothenburg, Sweden</strong>,
              and later hosted on the popular multiplayer portal <strong>GlobalFun</strong> (<code>globalfun.com</code>).
            </p>
            <p>
              Inspired by classic grid bombers yet given its own unmistakable personality, Teslatron stood out
              through its <strong>13&times;11 electrical arena</strong>, <strong>3-heart survival combat</strong>
              (instead of one-hit kills), real-time <strong>comic speech bubbles</strong> triggered mid-match with
              <code>ENTER</code>, a fiercely competitive ranking ladder crowned by <strong>Tesla God</strong>,
              and an iconic <strong>3-part mix-and-match face customizer</strong> offering 35,937 pilot combinations.
            </p>

            <h3>Historical Timeline</h3>
            <table class="wiki-table">
              <thead>
                <tr><th>Era</th><th>Milestone</th></tr>
              </thead>
              <tbody>
                <tr>
                  <td><strong>~2000&ndash;2002</strong></td>
                  <td>Created in Gothenburg, Sweden by <strong>Maciek Drejak</strong> (with <strong>Jesper &ldquo;Duffe&rdquo; Skoog</strong>) under <strong>Ninja Games</strong> as a lightweight Java Applet alongside sister titles like <em>Rollerboy</em> and <em>Rollerboy 2: Princess in Rollerland</em>.</td>
                </tr>
                <tr>
                  <td><strong>2002&ndash;2010</strong></td>
                  <td>Hosted and published through <strong>GlobalFun</strong> (<code>globalfun.com</code>). Players met in multiplayer rooms, customized faces and robot suits, battled across 4 classic maps (often 20-minute marathons), and chased leaderboard resets to claim the <strong>Tesla God</strong> rank.</td>
                </tr>
                <tr>
                  <td><strong>~2012</strong></td>
                  <td>As browser NPAPI Java Applets declined and GlobalFun pivoted away from web portals toward mobile games, the original Java servers went offline — leaving Teslatron unplayable for over a decade and remembered in nostalgic threads across Reddit and retro web-game forums.</td>
                </tr>
                <tr>
                  <td><strong>2026</strong></td>
                  <td>Community revival era: fan hobby recreations — including the Swedish public beta at <code>teslatron.se</code> and this <strong>100% pure Rust + WebAssembly</strong> non-profit restoration — brought Teslatron back to modern browsers with zero Java plugin required.</td>
                </tr>
              </tbody>
            </table>

            <div class="wiki-callout">
              <strong>Why Java Applets?</strong> In 2000&ndash;2004, before HTML5 Canvas or WebSockets existed,
              Java Applets were the only way to run smooth real-time TCP multiplayer inside Internet Explorer on
              Windows 98/XP — which is why every classic screenshot shows the signature <em>&ldquo;Java Applet Window&rdquo;</em>
              status bar and steaming coffee-cup title icon.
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
                <tr><th>Lead Creator</th><td>Maciek Drejak</td></tr>
                <tr><th>Co-Creator</th><td>Jesper &ldquo;Duffe&rdquo; Skoog</td></tr>
                <tr><th>Original Host</th><td>GlobalFun (<code>globalfun.com</code>)</td></tr>
                <tr><th>Original Era</th><td>~2000&ndash;2012</td></tr>
                <tr><th>Original Tech</th><td>Java Applet (Windows XP era)</td></tr>
                <tr><th>Genre</th><td>Multiplayer Arena Bomber</td></tr>
                <tr><th>Players</th><td>2&ndash;5 per room</td></tr>
                <tr><th>Arena Grid</th><td>13 &times; 11 tiles (33px native)</td></tr>
                <tr><th>Classic Maps</th><td>4 (Standard, One Passage, Walls, Hearts)</td></tr>
                <tr><th>Top Rank</th><td>Tesla God</td></tr>
                <tr><th>Face Combos</th><td>35,937 (33 &times; 33 &times; 33)</td></tr>
              </tbody>
            </table>
          </aside>
        </div>
        "##
        .to_string()
    }

    fn wiki_creators_html() -> String {
        r##"
        <div class="wiki-prose">
          <h3>Original Creators &amp; Studio Credits</h3>
          <p>
            Every pixel of Teslatron&rsquo;s charm traces back to its original Swedish creators and the early-2000s
            indie browser-game community in Gothenburg. This restoration exists purely as a non-profit tribute to their work.
          </p>

          <div class="wiki-credits-grid">
            <div class="wiki-credit-card">
              <div class="wiki-credit-head">
                <strong>Maciek Drejak</strong>
                <span class="era-tag classic">ORIGINAL CREATOR</span>
              </div>
              <p>
                Swedish programmer and game creator from <strong>Gothenburg</strong> who began coding at age 10.
                Under <strong>Ninja Games</strong> (and MD Labs), Maciek created <strong>Teslatron</strong> along with
                cult Java platformers <strong>Rollerboy</strong> and <strong>Rollerboy 2: Princess in Rollerland</strong>.
              </p>
              <p>
                <strong>Where he went next:</strong> In 2008, Maciek founded <strong>Northcube</strong> in Gothenburg.
                Noticing the sensitivity of the first iPhone&rsquo;s accelerometer, he invented <strong>Sleep Cycle</strong> (2009),
                which grew to over a million nightly users across 150+ countries and went public on Nasdaq Stockholm as
                <strong>Sleep Cycle AB</strong> (2021). He later co-founded <strong>Everdrone</strong> as CTO, building
                autonomous medical emergency drones that deliver defibrillators to cardiac arrest patients in under three
                minutes across Sweden and in UNICEF humanitarian corridors.
              </p>
            </div>

            <div class="wiki-credit-card">
              <div class="wiki-credit-head">
                <strong>Jesper &ldquo;Duffe&rdquo; Skoog</strong>
                <span class="era-tag classic">CO-CREATOR</span>
              </div>
              <p>
                Credited alongside Maciek Drejak in the original <strong>Ninja Games</strong> era of Teslatron.
                Together they crafted Teslatron&rsquo;s distinctive blend of tight 13&times;11 grid combat, quirky
                hand-pixelled robot suits, irreverent 3-slice cartoon faces, and playful multiplayer humor.
              </p>
              <p>
                Their crisp 33&times;33px pixel sprites — with bold black outlines, 2.5D top-face block bevels, and
                recolorable robot suits — remain immediately recognizable more than 25 years later.
              </p>
            </div>

            <div class="wiki-credit-card">
              <div class="wiki-credit-head">
                <strong>Ninja Games &amp; GlobalFun</strong>
                <span class="era-tag classic">STUDIO &amp; PORTAL</span>
              </div>
              <p>
                <strong>Ninja Games</strong> produced a memorable lineup of Swedish Java Applets in the early 2000s,
                including <em>Teslatron</em>, <em>Rollerboy</em>, and <em>Rollerboy 2</em>.
              </p>
              <p>
                <strong>GlobalFun</strong> (<code>globalfun.com</code>, GlobalFun AB) later acquired and hosted the
                games on its international browser portal, powering Teslatron&rsquo;s multiplayer lobbies, chatrooms,
                moderation team, and competitive rank leaderboards until the Java portal closed around 2012.
              </p>
            </div>

            <div class="wiki-credit-card">
              <div class="wiki-credit-head">
                <strong>Community &amp; Restoration Credits</strong>
                <span class="era-tag modern">PRESERVATION</span>
              </div>
              <p>
                <strong>Original Players &amp; Archivists:</strong> Countless fans who preserved screenshots, sprite
                sheets, rank names, and gameplay memories across Reddit (<code>r/AskGames</code>, <code>r/sweden</code>,
                <code>r/retrogaming</code>) for more than a decade after the servers shut down.
              </p>
              <p>
                <strong>Modern Revivals:</strong> Inspired by community revival efforts like the Swedish beta at
                <code>teslatron.se</code> (Dec 2026) and built here as an open-source, non-profit <strong>100% Rust +
                WebAssembly</strong> restoration (<code>IcyDev-rA/teslatron</code>) so anyone can play and study the
                classic game directly in any modern browser.
              </p>
            </div>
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
          <h3>Core Gameplay &amp; Technical Architecture</h3>
          <p>
            Unlike traditional one-hit-KO bomber games, Teslatron was tuned for sustained tactical duels where
            positioning, chain-reactions, and heart management decided every match.
          </p>

          <table class="wiki-table">
            <thead>
              <tr><th>System</th><th>Authentic Specification</th></tr>
            </thead>
            <tbody>
              <tr>
                <td><strong>Arena Dimensions</strong></td>
                <td><strong>{gw} &times; {gh} tiles</strong> (143 cells total). Native sprite tile size is <code>33&times;33 px</code>, rendered here at crisp integer 2&times; (<code>66&times;66 px</code>, <code>858&times;726</code> canvas) with nearest-neighbor pixel scaling.</td>
              </tr>
              <tr>
                <td><strong>Survival &amp; Lives</strong></td>
                <td>Each player starts with <strong>3 Hearts</strong> (expandable up to <strong>5 Hearts</strong>). Taking blast damage grants brief flashing invulnerability and triggers the classic shrinking red heart pop over the arena.</td>
              </tr>
              <tr>
                <td><strong>Electric Tesla Bombs</strong></td>
                <td>2.25-second pulsing fuse before detonating in a 4-way high-voltage cross. Blasts stop at steel walls, shatter blue energy blocks (dropping power-ups), and instantaneously <strong>chain-detonate</strong> any bomb caught in the beam.</td>
              </tr>
              <tr>
                <td><strong>4 Authentic Power-Ups</strong></td>
                <td>
                  <strong>Extra Bomb</strong> (up to {max_b} simultaneous bombs) &middot;
                  <strong>Lightning</strong> (blast radius up to {max_r} tiles) &middot;
                  <strong>Speed Boot</strong> (movement tier up to {max_s}) &middot;
                  <strong>Extra Heart</strong> (+1 life, max 5).
                </td>
              </tr>
              <tr>
                <td><strong>Face Slicer ({fc} &times; {fc} &times; {fc})</strong></td>
                <td>The original <code>anskten2.gif</code> sprite sheet stores <strong>{fc} portraits</strong> in a clean grid. Slicing each portrait into <strong>Top</strong> (hair/hat), <strong>Middle</strong> (eyes/glasses), and <strong>Bottom</strong> (mouth/chin) produces <strong>{combos}</strong> unique faces.</td>
              </tr>
              <tr>
                <td><strong>Suit Recoloring</strong></td>
                <td>The robot sprite sheet (<code>graphics.gif</code>) uses a neutral base suit ramp dynamically remapped to any chosen RGB color with 2-tone perceptual shading while preserving crisp black pixel outlines, visor highlights, and metal boots.</td>
              </tr>
              <tr>
                <td><strong>In-Game Speech Bubbles</strong></td>
                <td>Pressing <code>ENTER</code> mid-match opens a compact input bar; submitting pops a classic black-bordered white comic speech bubble floating directly above your robot inside the arena.</td>
              </tr>
            </tbody>
          </table>

          <div class="wiki-callout">
            <strong>Audio Note:</strong> Original Ninja Games <code>.au/.wav</code> recordings were lost when the
            old Java servers shut down. This restoration synthesizes 13 crisp retro sound effects natively in Rust
            through the Web Audio API (bomb plant, range-scaled electric blasts, distinct power-up chimes, countdown,
            Sudden Death klaxon, damage, elimination, speech pop, and victory fanfare).
          </div>
        </div>
        "##,
            gw = GRID_W,
            gh = GRID_H,
            max_b = MAX_BOMBS,
            max_r = MAX_RANGE,
            max_s = MAX_SPEED_LVL,
            fc = FACE_COUNT,
            combos = face_combos,
        )
    }

    fn wiki_maps_and_ranks_html() -> String {
        let mut classic_cards = String::new();
        for m in MapId::CLASSIC {
            classic_cards.push_str(&format!(
                r##"<div class="wiki-map-card"><canvas id="wiki-map-{slug}" width="130" height="110" class="wiki-map-canvas"></canvas><div><strong>{name}</strong></div><div class="wiki-map-desc">{desc}</div></div>"##,
                slug = m.slug(),
                name = escape_html(m.name()),
                desc = escape_html(m.description()),
            ));
        }

        let mut modern_cards = String::new();
        for m in MapId::MODERN {
            modern_cards.push_str(&format!(
                r##"<div class="wiki-map-card"><canvas id="wiki-map-{slug}" width="130" height="110" class="wiki-map-canvas"></canvas><div><strong>{name}</strong></div><div class="wiki-map-desc">{desc}</div></div>"##,
                slug = m.slug(),
                name = escape_html(m.name()),
                desc = escape_html(m.description()),
            ));
        }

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
          <h3>Classic 2002 Arenas <span class="era-tag classic">CLASSIC</span></h3>
          <p>The four original Ninja Games arenas preserved 1:1 from the Java Applet era (including <em>Hearts</em>&rsquo; iconic two center red hearts and <em>One Passage</em>&rsquo;s central choke):</p>
          <div class="wiki-map-grid">{classic_cards}</div>

          <h3 style="margin-top:10px;">Modern Restoration Arenas <span class="era-tag modern">MODERN</span> <span class="custom-tag">CUSTOM</span></h3>
          <p>Four new symmetrical arenas designed specifically for this restoration (excluded automatically when <strong>Pure 2002</strong> mode is enabled in the Lobby):</p>
          <div class="wiki-map-grid">{modern_cards}</div>

          <h3 style="margin-top:10px;">Competitive Rank Ladder &amp; &ldquo;Tesla God&rdquo;</h3>
          <p>
            On GlobalFun, Teslatron featured a persistent rating ladder culminating in the legendary
            <strong>Tesla God</strong> title — a rank so prized that players still recall leaderboard resets
            more than 20 years later. Our restoration preserves the climb up to Tesla God:
          </p>
          <table class="wiki-table wiki-ranks-table">
            <thead><tr><th>Rank Title</th><th>Minimum Arena Rating</th></tr></thead>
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
          <h3>The Famous &ldquo;Half-Tile Block Walk&rdquo; Glitch</h3>
          <p>
            Every veteran Teslatron player remembers one legendary multiplayer quirk from the original Java Applet:
            if you positioned your robot slightly offset (<strong>half-tile</strong>) and held a movement key straight
            into a solid blue block or steel wall, <strong>your own screen stopped you at the block</strong> — yet
            because of client/server movement prediction desync, <strong>every other player in the room saw your robot
            keep walking right past the block!</strong>
          </p>
          <p>
            The illusion lasted only as long as you kept holding the direction key without getting hurt. The instant
            you released the key or took blast damage, your position snapped straight back to the exact tile where the
            glitch started from everyone else&rsquo;s point of view.
          </p>
          <div class="wiki-callout">
            <strong>Preserved in Rust:</strong> This restoration faithfully preserves the classic half-tile block walk
            behavior in <code>src/game.rs</code> (with a subtle ghost phantom indicator so you can watch how remote
            players/bots see your desynced walk, snapping back cleanly the moment you stop walking or take damage!).
          </div>

          <h3>Classic Community Memories &amp; Lore</h3>
          <ul class="wiki-list">
            <li>
              <strong>20:00 Marathon Rooms:</strong> While quick <code>4:00</code> arcade rounds are great for fast
              skirmishes, classic GlobalFun rooms famously ran <strong>20:00</strong> timers where top players chatted
              mid-match using speech bubbles, baited chain traps, and fought tense wars of attrition.
            </li>
            <li>
              <strong>Remembered Leaderboard Legends:</strong> In nostalgic <code>r/AskGames</code> threads recalling the
              GlobalFun days, former Tesla God holders fondly remembered fierce rivals at the top of the charts including
              <em>Domina</em>, <em>Chuska</em>, <em>Royce Da</em>, and <em>Di Di</em>.
            </li>
            <li>
              <strong>Sudden Death Spiral:</strong> When a match reached its final 30 seconds, indestructible steel walls
              began slamming down clockwise around the perimeter — forcing remaining survivors into a frantic center
              showdown where even a dropped bomb could be crushed cleanly back to your inventory.
            </li>
            <li>
              <strong>Half-Second Chain-Snipes:</strong> Because explosions immediately detonate any bomb touched by a
              lightning ray, skilled players lined up multi-bomb relays down entire corridors to snipe opponents from
              across the 13&times;11 arena before they could react.
            </li>
          </ul>
        </div>
        "##
        .to_string()
    }

    fn wiki_restoration_html() -> String {
        r##"
        <div class="wiki-prose">
          <h3>About This Rust + WebAssembly Restoration</h3>
          <p>
            This project (<code>IcyDev-rA/teslatron</code>) rebuilds Teslatron from the ground up in
            <strong>100% pure Rust compiled to WebAssembly</strong> (<code>wasm32-unknown-unknown</code>), with zero
            JavaScript gameplay logic and zero external runtime frameworks.
          </p>

          <table class="wiki-table">
            <thead>
              <tr><th>Category</th><th>Classic 2002 Core vs. Custom Restoration Extensions</th></tr>
            </thead>
            <tbody>
              <tr>
                <td><strong>Classic Core</strong></td>
                <td>Exact 13&times;11 grid, 4 original 2002 maps, authentic lossless RLE sprite sheets, 35,937 face combos, RGB suit painting, 3-heart survival, 4 power-ups, <code>ENTER</code> speech bubbles, half-tile block glitch, 20:00 Classic timer, and 1:1 Windows XP Luna Blue Java Applet window chrome.</td>
              </tr>
              <tr>
                <td><strong>Custom Backend<br/><span class="custom-tag">CUSTOM</span></strong></td>
                <td>Clearly isolated in <code>src/custom.rs</code> and tagged <code>[CUSTOM FEATURE]</code> in code: optional Lobby mutators (<strong>Bomb Kick</strong>, <strong>2&times; Hyper Loot</strong>, <strong>Mega Start</strong>, <strong>Arcade Callouts / Bot Banter / Quick Taunts 1&ndash;4 / Post-Match Awards</strong>), 4 Modern arenas, 4-level tactical BFS Bot AI (<em>Easy</em> to <em>Master</em>), Lobby map voting, universal browser <strong>Gamepad API</strong> support, customizable hotkeys in <strong>Settings</strong>, and this internal Wiki.</td>
              </tr>
              <tr>
                <td><strong>Pure 2002 Mode</strong></td>
                <td>Click <strong>Pure 2002</strong> in the Match Lobby to disable all gameplay mutators and restrict random/bot map voting strictly to the 4 original 2002 Ninja Games maps.</td>
              </tr>
            </tbody>
          </table>

          <div class="wiki-callout">
            <strong>Non-Profit Preservation Notice:</strong> Original Rust, HTML, and CSS source code is open-source
            under the MIT License. Original Teslatron sprites and logos remain the property of their original creators
            (<strong>Ninja Games</strong> — Maciek Drejak &amp; Jesper &ldquo;Duffe&rdquo; Skoog). This project is
            strictly non-profit and built for nostalgia and web-gaming history preservation.
          </div>
        </div>
        "##
        .to_string()
    }
}
