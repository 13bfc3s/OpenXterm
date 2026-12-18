//! Tests for `openxterm::controllers::scheme_io`.

use openxterm::collection_schemes::COLLECTION_SCHEMES;
use openxterm::controllers::scheme_io::{
    detect_format, export_scheme, format_hex, parse_hex, parse_scheme, unique_name, SchemeFormat,
};

fn sixteen() -> [[u8; 3]; 16] {
    let mut ansi = [[0u8; 3]; 16];
    for (index, slot) in ansi.iter_mut().enumerate() {
        let step = (index as u8) * 16;
        *slot = [step, 255 - step, 128];
    }
    ansi
}

const TERMINAL_SEXY: &str = r##"{
  "name": "Gotham",
  "author": "whatyouhide",
  "background": "#0c1014",
  "foreground": "#98d1ce",
  "color": [
    "#0a0f14", "#c33027", "#26a98b", "#edb54b",
    "#195465", "#4e5165", "#33859d", "#98d1ce",
    "#10151b", "#d26939", "#081f2d", "#245361",
    "#093748", "#888ba5", "#599caa", "#d3ebe9"
  ]
}"##;

const WINDOWS_TERMINAL: &str = r##"{
  "name": "Campbell",
  "background": "#0C0C0C",
  "foreground": "#CCCCCC",
  "black": "#0C0C0C",
  "red": "#C50F1F",
  "green": "#13A10E",
  "yellow": "#C19C00",
  "blue": "#0037DA",
  "purple": "#881798",
  "cyan": "#3A96DD",
  "white": "#CCCCCC",
  "brightBlack": "#767676",
  "brightRed": "#E74856",
  "brightGreen": "#16C60C",
  "brightYellow": "#F9F1A5",
  "brightBlue": "#3B78FF",
  "brightPurple": "#B4009E",
  "brightCyan": "#61D6D6",
  "brightWhite": "#F2F2F2"
}"##;

const XRESOURCES: &str = "\
! Solarized Dark, as everyone publishes it
*background: #002b36
*foreground: #839496
#define S_base03 #002b36
*.color0:  #073642
*.color1:  #dc322f
*.color2:  #859900
*.color3:  #b58900
*.color4:  #268bd2
*.color5:  #d33682
*.color6:  #2aa198
*.color7:  #eee8d5
URxvt*color8:  #002b36
URxvt*color9:  #cb4b16
xterm.vt100.color10: #586e75
*.color11: #657b83
*.color12: #839496
*.color13: #6c71c4
*.color14: #93a1a1
*.color15: #fdf6e3
";

#[test]
fn a_color_is_read_in_every_form_a_scheme_publishes_it() {
    assert_eq!(parse_hex("#0c1014"), Some([0x0c, 0x10, 0x14]));
    assert_eq!(parse_hex("0c1014"), Some([0x0c, 0x10, 0x14]));
    assert_eq!(parse_hex("  #0C1014  "), Some([0x0c, 0x10, 0x14]));
    // Three digits repeat, as CSS and X11 both do, so `#f0a` reaches 255 rather
    // than stopping at 240.
    assert_eq!(parse_hex("#f0a"), Some([255, 0, 170]));
    // X11's own resource syntax, which real .Xresources files use.
    assert_eq!(parse_hex("rgb:00/2b/36"), Some([0x00, 0x2b, 0x36]));
    assert_eq!(parse_hex("rgb:0/b/f"), Some([0, 187, 255]));
    assert_eq!(parse_hex("rgb:0000/8080/ffff"), Some([0, 0x80, 0xff]));

    assert_eq!(parse_hex(""), None);
    assert_eq!(parse_hex("#12345"), None);
    assert_eq!(parse_hex("#gggggg"), None);
    assert_eq!(parse_hex("black"), None);
    assert_eq!(parse_hex("rgb:00/2b"), None);
    assert_eq!(parse_hex("rgb:00/2b/36/40"), None);
}

#[test]
fn colors_are_written_in_the_form_every_importer_reads() {
    assert_eq!(format_hex([0x0c, 0x10, 0x14]), "#0c1014");
    assert_eq!(format_hex([255, 255, 255]), "#ffffff");
    assert_eq!(format_hex([0, 0, 0]), "#000000");
    // Round-trips, which is what makes export and import inverses.
    for slot in sixteen() {
        assert_eq!(parse_hex(&format_hex(slot)), Some(slot));
    }
}

#[test]
fn the_format_is_detected_rather_than_asked_for() {
    // Someone pasting a scheme in has no reason to know which of three formats
    // they have.
    assert_eq!(detect_format(TERMINAL_SEXY), SchemeFormat::Json);
    assert_eq!(detect_format("  \n {\"a\":1}"), SchemeFormat::Json);
    assert_eq!(detect_format(XRESOURCES), SchemeFormat::Xresources);
    assert_eq!(detect_format("*.color0: #000"), SchemeFormat::Xresources);
}

#[test]
fn a_terminal_sexy_scheme_imports_with_its_credit_intact() {
    let scheme = parse_scheme(TERMINAL_SEXY).expect("terminal.sexy JSON");
    assert_eq!(scheme.name, "Gotham");
    assert_eq!(scheme.author.as_deref(), Some("whatyouhide"));
    assert_eq!(scheme.background, [0x0c, 0x10, 0x14]);
    assert_eq!(scheme.foreground, [0x98, 0xd1, 0xce]);
    assert_eq!(scheme.ansi[0], [0x0a, 0x0f, 0x14]);
    assert_eq!(scheme.ansi[15], [0xd3, 0xeb, 0xe9]);
}

#[test]
fn a_windows_terminal_scheme_imports_from_its_named_slots() {
    // Its slots are named rather than indexed, and it calls magenta "purple".
    let scheme = parse_scheme(WINDOWS_TERMINAL).expect("Windows Terminal JSON");
    assert_eq!(scheme.name, "Campbell");
    assert_eq!(scheme.author, None);
    assert_eq!(scheme.ansi[0], [0x0c, 0x0c, 0x0c]);
    assert_eq!(scheme.ansi[5], [0x88, 0x17, 0x98]);
    assert_eq!(scheme.ansi[13], [0xb4, 0x00, 0x9e]);
    assert_eq!(scheme.ansi[15], [0xf2, 0xf2, 0xf2]);

    // `magenta` is accepted as well, since schemes in the wild use each name.
    let magenta = WINDOWS_TERMINAL
        .replace("\"purple\"", "\"magenta\"")
        .replace("\"brightPurple\"", "\"brightMagenta\"");
    assert_eq!(parse_scheme(&magenta).unwrap().ansi[5], [0x88, 0x17, 0x98]);
}

#[test]
fn an_xresources_file_imports_whatever_prefix_it_uses() {
    // `*.color0`, `URxvt*color8` and `xterm.vt100.color10` all name a slot; the
    // resource is the last component, not the whole key.
    let scheme = parse_scheme(XRESOURCES).expect("Xresources");
    assert_eq!(scheme.background, [0x00, 0x2b, 0x36]);
    assert_eq!(scheme.foreground, [0x83, 0x94, 0x96]);
    assert_eq!(scheme.ansi[0], [0x07, 0x36, 0x42]);
    assert_eq!(scheme.ansi[8], [0x00, 0x2b, 0x36]);
    assert_eq!(scheme.ansi[10], [0x58, 0x6e, 0x75]);
    assert_eq!(scheme.ansi[15], [0xfd, 0xf6, 0xe3]);
    // The file names no scheme, so the caller has to; nothing is invented.
    assert!(scheme.name.is_empty());
}

#[test]
fn an_xresources_file_that_omits_the_two_defaults_still_imports() {
    // Background and foreground are the two an .Xresources most often leaves to
    // the terminal, and they are recoverable from the palette.
    let palette_only: String = XRESOURCES
        .lines()
        .filter(|line| !line.starts_with("*background") && !line.starts_with("*foreground"))
        .collect::<Vec<_>>()
        .join("\n");
    let scheme = parse_scheme(&palette_only).expect("palette-only Xresources");
    assert_eq!(scheme.background, scheme.ansi[0]);
    assert_eq!(scheme.foreground, scheme.ansi[7]);
}

#[test]
fn a_comment_or_a_cpp_define_is_not_a_color() {
    // `#define S_base03 #002b36` is a definition, not a resource line, and `!`
    // is Xresources' comment marker.
    let text = "\
! *.color0: #ff0000
#define BAD #00ff00
*.color0: #111111
";
    // Only one real slot, so this fails on the missing fifteen rather than
    // silently taking the commented-out red.
    let error = parse_scheme(text).expect_err("15 slots missing");
    assert!(error.contains("16"), "{error}");
    assert!(!error.contains("ff0000"), "{error}");
}

#[test]
fn a_named_color_is_skipped_rather_than_failing_the_paste() {
    // `*background: black` is legal Xresources and not something to guess at,
    // but it must not take the fifteen slots that did parse down with it.
    let text = format!("{XRESOURCES}\n*background: black\n");
    let scheme = parse_scheme(&text).expect("named background skipped");
    // The earlier hex value stands; the unparseable line changed nothing.
    assert_eq!(scheme.background, [0x00, 0x2b, 0x36]);
}

#[test]
fn the_errors_are_written_for_whoever_pasted_the_text() {
    let empty = parse_scheme("   ").expect_err("nothing pasted");
    assert!(empty.to_lowercase().contains("paste"), "{empty}");

    let not_json = parse_scheme("{ nope }").expect_err("bad JSON");
    assert!(not_json.contains("JSON"), "{not_json}");

    let short =
        parse_scheme(r##"{"background":"#000","foreground":"#fff","color":["#000","#111"]}"##)
            .expect_err("2 colors");
    assert!(short.contains("16"), "{short}");
    assert!(short.contains('2'), "{short}");

    let no_colors =
        parse_scheme(r##"{"background":"#000","foreground":"#fff"}"##).expect_err("no palette");
    assert!(no_colors.contains("color"), "{no_colors}");

    let no_background =
        parse_scheme(r##"{"foreground":"#fff","color":[]}"##).expect_err("no background");
    assert!(no_background.contains("background"), "{no_background}");

    let bad_slot = parse_scheme(
        r##"{"background":"#000","foreground":"#fff","color":["nope","#111","#222","#333",
            "#444","#555","#666","#777","#888","#999","#aaa","#bbb","#ccc","#ddd","#eee","#fff"]}"##,
    )
    .expect_err("slot 0 is not a color");
    assert!(bad_slot.contains('0'), "{bad_slot}");

    let prose =
        parse_scheme("I would like the Dracula theme please").expect_err("prose is not a scheme");
    assert!(prose.contains("Xresources"), "{prose}");
}

#[test]
fn export_and_import_are_inverses() {
    let ansi = sixteen();
    let text = export_scheme("Mine", Some("me"), [1, 2, 3], [250, 251, 252], &ansi);
    let back = parse_scheme(&text).expect("our own export");
    assert_eq!(back.name, "Mine");
    assert_eq!(back.author.as_deref(), Some("me"));
    assert_eq!(back.background, [1, 2, 3]);
    assert_eq!(back.foreground, [250, 251, 252]);
    assert_eq!(back.ansi, ansi);
}

#[test]
fn an_exported_scheme_is_the_shape_terminal_sexy_publishes() {
    // That format rather than one of our own, so an export can be pasted
    // straight into terminal.sexy's editor.
    let text = export_scheme("Mine", None, [0, 0, 0], [255, 255, 255], &sixteen());
    assert!(text.contains("\"color\": ["), "{text}");
    assert!(text.contains("\"background\": \"#000000\""), "{text}");
    // No author key at all when there is none, rather than an empty string.
    assert!(!text.contains("author"), "{text}");
    assert_eq!(text.matches("#").count(), 16 + 2);
    let value: serde_json::Value = serde_json::from_str(&text).expect("valid JSON");
    assert_eq!(value["color"].as_array().expect("array").len(), 16);
}

#[test]
fn a_name_holding_a_quote_survives_the_export() {
    // A scheme name is user input. Hand-escaping it is how an export becomes
    // invalid JSON that reimports as an error.
    let text = export_scheme(
        "He said \"blue\"\\dark\n",
        None,
        [0, 0, 0],
        [255, 255, 255],
        &sixteen(),
    );
    let back = parse_scheme(&text).expect("still valid JSON");
    assert_eq!(back.name, "He said \"blue\"\\dark");
}

#[test]
fn every_bundled_scheme_survives_a_round_trip() {
    // The strongest available check that the two directions agree: nineteen
    // real schemes, exported and read back.
    for scheme in &COLLECTION_SCHEMES {
        let colors = scheme.rgb_colors();
        let text = export_scheme(
            scheme.name,
            Some(scheme.author),
            colors.background,
            colors.foreground,
            &colors.ansi,
        );
        let back = parse_scheme(&text).unwrap_or_else(|error| panic!("{}: {error}", scheme.name));
        assert_eq!(back.name, scheme.name);
        assert_eq!(back.author.as_deref(), Some(scheme.author));
        assert_eq!(back.background, colors.background, "{}", scheme.name);
        assert_eq!(back.foreground, colors.foreground, "{}", scheme.name);
        assert_eq!(back.ansi, colors.ansi, "{}", scheme.name);
    }
}

#[test]
fn an_imported_scheme_becomes_a_savable_entry() {
    let scheme = parse_scheme(TERMINAL_SEXY).expect("terminal.sexy JSON");
    let config = scheme.to_config("Gotham (imported)".to_string());
    assert_eq!(config.name, "Gotham (imported)");
    assert_eq!(config.background, scheme.background);
    assert_eq!(config.foreground, scheme.foreground);
    assert_eq!(config.ansi, scheme.ansi);
}

#[test]
fn a_colliding_name_is_renamed_rather_than_overwriting() {
    // Half the schemes on the internet are called Solarized Dark and one of
    // them is already built in. The alternative to renaming is refusing the
    // import or silently replacing a scheme the user built.
    let taken = vec!["Solarized Dark".to_string(), "Mine (2)".to_string()];
    assert_eq!(unique_name("Nord", &taken), "Nord");
    assert_eq!(unique_name("Solarized Dark", &taken), "Solarized Dark (2)");
    // Case-insensitive: two schemes differing only in case are
    // indistinguishable in a picker.
    assert_eq!(unique_name("solarized dark", &taken), "solarized dark (2)");
    assert_eq!(unique_name("Mine", &taken), "Mine");
    let crowded = vec!["A".to_string(), "A (2)".to_string(), "A (3)".to_string()];
    assert_eq!(unique_name("A", &crowded), "A (4)");
    // An unnamed import still gets a usable name, and space is not a name.
    assert_eq!(unique_name("", &taken), "Imported");
    assert_eq!(unique_name("   ", &taken), "Imported");
    assert_eq!(unique_name("  Nord  ", &taken), "Nord");
}
