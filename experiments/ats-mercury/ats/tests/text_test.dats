#include "share/atspre_staload.hats"

staload "text.sats"

(* Test helpers. Each check records one assertion and prints the first
   diagnostic for a failure. main0 exits nonzero when any check fails. *)

fun check_bool
  (name: string, got: bool, want: bool,
   passed: &int >> int, failed: &int >> int): void =
  if got = want then let
    val () = passed := passed + 1
  in end
  else let
    val () = failed := failed + 1
    val () = println!("FAIL ", name, ": got ", got, " want ", want)
  in end

fun check_int
  (name: string, got: int, want: int,
   passed: &int >> int, failed: &int >> int): void =
  if got = want then let
    val () = passed := passed + 1
  in end
  else let
    val () = failed := failed + 1
    val () = println!("FAIL ", name, ": got ", got, " want ", want)
  in end

fun check_str
  (name: string, got: string, want: string,
   passed: &int >> int, failed: &int >> int): void =
  if got = want then let
    val () = passed := passed + 1
  in end
  else let
    val () = failed := failed + 1
    val () = println!("FAIL ", name, ": got [", got, "] want [", want, "]")
  in end

fun decode_check
  (name: string, text: string, at: int, want_cp: int, want_len: int,
   passed: &int >> int, failed: &int >> int): void = let
  var ln: int = 0
  val cp = text_decode_at(text, at, ln)
  val () = check_int(name, cp, want_cp, passed, failed)
  val () = check_int(name, ln, want_len, passed, failed)
in end

fun str_concat (a: string, b: string): string =
  g0ofg1_string(strptr2string(string_append(a, b)))

fun repeat_string (unit: string, count: int): string =
  if count <= 0 then ""
  else if count = 1 then unit
  else if count % 2 = 0 then let
    val half = repeat_string(unit, count / 2)
  in
    str_concat(half, half)
  end else
    str_concat(unit, repeat_string(unit, count - 1))

implement main0 () = let
  var passed: int = 0
  var failed: int = 0

  (* UTF-8 decoding: valid scalar boundaries. *)
  val () = decode_check("decode ascii A", "A", 0, 65, 1, passed, failed)
  val () = decode_check("decode e-acute", "\303\251", 0, 233, 2, passed, failed)
  val () = decode_check("decode CJK", "你", 0, 20320, 3, passed, failed)
  val () = decode_check("decode emoji", "😀", 0, 128512, 4, passed, failed)
  val () = decode_check("decode combining acute", "\314\201", 0, 769, 2, passed, failed)
  val () = decode_check("decode zero-width space", "\342\200\213", 0, 8203, 3, passed, failed)
  val () = decode_check("decode U+007F", "\177", 0, 0x7F, 1, passed, failed)
  val () = decode_check("decode U+0080", "\302\200", 0, 0x80, 2, passed, failed)
  val () = decode_check("decode U+07FF", "\337\277", 0, 0x7FF, 2, passed, failed)
  val () = decode_check("decode U+0800", "\340\240\200", 0, 0x800, 3, passed, failed)
  val () = decode_check("decode U+D7FF", "\355\237\277", 0, 0xD7FF, 3, passed, failed)
  val () = decode_check("decode U+E000", "\356\200\200", 0, 0xE000, 3, passed, failed)
  val () = decode_check("decode U+FFFF", "\357\277\277", 0, 0xFFFF, 3, passed, failed)
  val () = decode_check("decode U+10000", "\360\220\200\200", 0, 0x10000, 4, passed, failed)
  val () = decode_check("decode U+10FFFF", "\364\217\277\277", 0, 0x10FFFF, 4, passed, failed)

  (* UTF-8 decoding: invalid sequences consume one byte. *)
  val () = decode_check("decode lone continuation", "\200", 0, ~1, 1, passed, failed)
  val () = decode_check("decode truncated 2-byte", "\303", 0, ~1, 1, passed, failed)
  val () = decode_check("decode truncated 3-byte", "\344\275", 0, ~1, 1, passed, failed)
  val () = decode_check("decode overlong C0 AF", "\300\257", 0, ~1, 1, passed, failed)
  val () = decode_check("decode overlong E0", "\340\237\277", 0, ~1, 1, passed, failed)
  val () = decode_check("decode surrogate", "\355\240\200", 0, ~1, 1, passed, failed)
  val () = decode_check("decode overlong F0", "\360\217\277\277", 0, ~1, 1, passed, failed)
  val () = decode_check("decode above U+10FFFF", "\364\220\200\200", 0, ~1, 1, passed, failed)
  val () = decode_check("decode 0xFF", "\377", 0, ~1, 1, passed, failed)
  val () = decode_check("decode bad continuation", "\344A", 0, ~1, 1, passed, failed)
  val () = decode_check("decode out of bounds", "ab", 2, ~1, 0, passed, failed)
  val () = decode_check("decode negative offset", "ab", ~1, ~1, 0, passed, failed)
  val () = decode_check("decode after invalid byte", "\377A", 1, 65, 1, passed, failed)

  (* Character display width. *)
  val () = check_int("width a", text_char_width(0x61), 1, passed, failed)
  val () = check_int("width middle dot", text_char_width(0x00B7), 1, passed, failed)
  val () = check_int("width ellipsis", text_char_width(0x2026), 1, passed, failed)
  val () = check_int("width em dash", text_char_width(0x2014), 1, passed, failed)
  val () = check_int("width black circle", text_char_width(0x25CF), 1, passed, failed)
  val () = check_int("width multiplication", text_char_width(0x00D7), 1, passed, failed)
  val () = check_int("width CJK", text_char_width(0x4F60), 2, passed, failed)
  val () = check_int("width combining acute", text_char_width(0x0301), 0, passed, failed)
  val () = check_int("width zero-width space", text_char_width(0x200B), 0, passed, failed)
  val () = check_int("width emoji", text_char_width(0x1F600), 2, passed, failed)
  val () = check_int("width control ESC", text_char_width(0x1B), 0, passed, failed)
  val () = check_int("width DEL", text_char_width(0x7F), 0, passed, failed)
  val () = check_int("width C1 control", text_char_width(0x9B), 0, passed, failed)
  val () = check_int("width variation selector", text_char_width(0xFE0F), 0, passed, failed)
  val () = check_int("width BOM", text_char_width(0xFEFF), 0, passed, failed)
  val () = check_int("width fullwidth bang", text_char_width(0xFF01), 2, passed, failed)
  val () = check_int("width ideographic space", text_char_width(0x3000), 2, passed, failed)
  val () = check_int("width U+1100", text_char_width(0x1100), 2, passed, failed)
  val () = check_int("width U+1160", text_char_width(0x1160), 1, passed, failed)
  val () = check_int("width U+2E80", text_char_width(0x2E80), 2, passed, failed)
  val () = check_int("width U+A4CF", text_char_width(0xA4CF), 2, passed, failed)
  val () = check_int("width U+A4D0", text_char_width(0xA4D0), 1, passed, failed)
  val () = check_int("width U+AC00", text_char_width(0xAC00), 2, passed, failed)
  val () = check_int("width U+D7A3", text_char_width(0xD7A3), 2, passed, failed)
  val () = check_int("width U+F900", text_char_width(0xF900), 2, passed, failed)
  val () = check_int("width U+FAFF", text_char_width(0xFAFF), 2, passed, failed)
  val () = check_int("width U+FE10", text_char_width(0xFE10), 2, passed, failed)
  val () = check_int("width U+FE6F", text_char_width(0xFE6F), 2, passed, failed)
  val () = check_int("width U+FF00", text_char_width(0xFF00), 2, passed, failed)
  val () = check_int("width U+FF60", text_char_width(0xFF60), 2, passed, failed)
  val () = check_int("width U+FFE0", text_char_width(0xFFE0), 2, passed, failed)
  val () = check_int("width U+FFE6", text_char_width(0xFFE6), 2, passed, failed)
  val () = check_int("width U+20000", text_char_width(0x20000), 2, passed, failed)
  val () = check_int("width U+3FFFD", text_char_width(0x3FFFD), 2, passed, failed)
  val () = check_int("width U+1F300", text_char_width(0x1F300), 2, passed, failed)
  val () = check_int("width U+1FAFF", text_char_width(0x1FAFF), 2, passed, failed)
  val () = check_int("width bidi control", text_char_width(0x202A), 1, passed, failed)
  val () = check_int("width negative cp", text_char_width(~1), 0, passed, failed)
  val () = check_int("width surrogate cp", text_char_width(0xD800), 0, passed, failed)
  val () = check_int("width above max cp", text_char_width(0x110000), 0, passed, failed)

  (* String display width. *)
  val () = check_int("display hello", text_display_width("hello"), 5, passed, failed)
  val () = check_int("display CJK", text_display_width("你好"), 4, passed, failed)
  val () = check_int("display combining", text_display_width("e\314\201"), 1, passed, failed)
  val () = check_int("display zero-width space", text_display_width("a\342\200\213b"), 2, passed, failed)
  val () = check_int("display emoji", text_display_width("😀"), 2, passed, failed)
  val () = check_int("display empty", text_display_width(""), 0, passed, failed)
  val () = check_int("display invalid byte", text_display_width("\377"), 1, passed, failed)
  val () = check_int("display mixed invalid", text_display_width("a\377b"), 3, passed, failed)
  val () = check_int("display control", text_display_width("a\033b"), 2, passed, failed)

  (* Sanitisation. *)
  val () = check_str("sanitize keeps tab/newline", text_sanitize("a\tb\nc"), "a\tb\nc", passed, failed)
  val () = check_str("sanitize controls", text_sanitize("\001\177\033"), "\357\277\275\357\277\275\357\277\275", passed, failed)
  val () = check_str("sanitize C1 control", text_sanitize("\302\205"), "\357\277\275", passed, failed)
  val () = check_str("sanitize keeps NBSP", text_sanitize("\302\240"), "\302\240", passed, failed)
  val () = check_str("sanitize keeps ZWSP", text_sanitize("\342\200\213"), "\342\200\213", passed, failed)
  val () = check_str("sanitize bidi ALM", text_sanitize("\330\234"), "\357\277\275", passed, failed)
  val () = check_str("sanitize bidi LRM", text_sanitize("\342\200\216"), "\357\277\275", passed, failed)
  val () = check_str("sanitize bidi RLM", text_sanitize("\342\200\217"), "\357\277\275", passed, failed)
  val () = check_str("sanitize bidi LRE", text_sanitize("\342\200\252"), "\357\277\275", passed, failed)
  val () = check_str("sanitize bidi RLO", text_sanitize("\342\200\256"), "\357\277\275", passed, failed)
  val () = check_str("sanitize bidi LRI", text_sanitize("\342\201\246"), "\357\277\275", passed, failed)
  val () = check_str("sanitize bidi PDI", text_sanitize("\342\201\251"), "\357\277\275", passed, failed)
  val () = check_str("sanitize line separator", text_sanitize("\342\200\250"), "\357\277\275", passed, failed)
  val () = check_str("sanitize paragraph separator", text_sanitize("\342\200\251"), "\357\277\275", passed, failed)
  val () = check_str("sanitize invalid byte", text_sanitize("\377"), "\357\277\275", passed, failed)
  val () = check_str("sanitize leaves ESC text", text_sanitize("\033[31m"), "\357\277\275[31m", passed, failed)
  val () = check_str("sanitize preserves unicode", text_sanitize("é你好😀"), "é你好😀", passed, failed)

  (* Single-line normalisation. *)
  val () = check_str("single_line collapse", text_single_line("  hello \t world\n"), "hello world", passed, failed)
  val () = check_str("single_line unicode spaces", text_single_line("a\302\240b\343\200\200c"), "a b c", passed, failed)
  val () = check_str("single_line U+2028", text_single_line("a\342\200\250b"), "a\357\277\275b", passed, failed)
  val () = check_str("single_line control", text_single_line("a\001b"), "a\357\277\275b", passed, failed)
  val () = check_str("single_line blank", text_single_line("  \t\n  "), "", passed, failed)
  val () = check_str("single_line invalid", text_single_line("a\377b"), "a\357\277\275b", passed, failed)
  val () = check_str("single_line CRLF", text_single_line("one\r\ntwo"), "one\357\277\275 two", passed, failed)
  val long_words = repeat_string("ab ", 1000)
  val expected_single = str_concat(repeat_string("ab ", 666), "ab")
  val () = check_str("single_line long limit", text_single_line(long_words), expected_single, passed, failed)

  (* Padding. *)
  val () = check_str("pad_right abc", text_pad_right("abc", 5), "abc  ", passed, failed)
  val () = check_str("pad_right CJK", text_pad_right("你好", 5), "你好 ", passed, failed)
  val () = check_str("pad_left abc", text_pad_left("abc", 5), "  abc", passed, failed)
  val () = check_str("pad_left CJK", text_pad_left("你好", 5), " 你好", passed, failed)
  val () = check_str("pad_right narrow", text_pad_right("abcdef", 3), "abcdef", passed, failed)
  val () = check_str("pad_left narrow", text_pad_left("abcdef", 3), "abcdef", passed, failed)
  val () = check_str("pad_right combining", text_pad_right("e\314\201", 3), "e\314\201  ", passed, failed)
  val () = check_str("pad_left emoji", text_pad_left("😀", 4), "  😀", passed, failed)
  val () = check_str("pad_right zero width", text_pad_right("abc", 0), "abc", passed, failed)
  val () = check_str("pad_right negative width", text_pad_right("abc", ~2), "abc", passed, failed)
  val () = check_str("pad_left empty", text_pad_left("", 3), "   ", passed, failed)

  (* Width-aware truncation. *)
  val () = check_str("truncate fits", text_truncate_width("hello", 10), "hello", passed, failed)
  val () = check_str("truncate exact", text_truncate_width("hello", 5), "hello", passed, failed)
  val () = check_str("truncate ASCII", text_truncate_width("hello world", 8), "hello w…", passed, failed)
  val () = check_str("truncate CJK", text_truncate_width("你好世界", 5), "你好…", passed, failed)
  val () = check_str("truncate width 1", text_truncate_width("hello", 1), "…", passed, failed)
  val () = check_str("truncate width 0", text_truncate_width("hello", 0), "", passed, failed)
  val () = check_str("truncate negative", text_truncate_width("hello", ~3), "", passed, failed)
  val () = check_str("truncate mixed boundary", text_truncate_width("a你", 2), "a…", passed, failed)
  val () = check_str("truncate wide too large", text_truncate_width("你好", 1), "…", passed, failed)
  val () = check_str("truncate emoji", text_truncate_width("😀😀", 3), "😀…", passed, failed)
  val () = check_str("truncate emoji tight", text_truncate_width("😀😀", 2), "…", passed, failed)
  val () = check_str("truncate keeps combining", text_truncate_width("e\314\201xyz", 3), "e\314\201x…", passed, failed)
  val () = check_str("truncate invalid", text_truncate_width("\377abc", 2), "\357\277\275…", passed, failed)
  val () = check_str("truncate long", text_truncate_width(repeat_string("a", 1000), 10), "aaaaaaaaa…", passed, failed)
  val () = check_bool("truncate bound ASCII",
                      text_display_width(text_truncate_width("hello world", 8)) <= 8,
                      true, passed, failed)
  val () = check_bool("truncate bound CJK",
                      text_display_width(text_truncate_width("你好世界", 5)) <= 5,
                      true, passed, failed)

  (* Wrapping. *)
  val () = check_str("wrap width 0", text_wrap("hello", 0), "hello", passed, failed)
  val () = check_str("wrap negative width", text_wrap("hello", ~3), "hello", passed, failed)
  val () = check_str("wrap exact", text_wrap("hello", 5), "hello", passed, failed)
  val () = check_str("wrap hard", text_wrap("abcdefgh", 3), "abc\ndef\ngh", passed, failed)
  val () = check_str("wrap spaces", text_wrap("hello world", 5), "hello\n worl\nd", passed, failed)
  val () = check_str("wrap preserves newline", text_wrap("ab\ncd", 5), "ab\ncd", passed, failed)
  val () = check_str("wrap blank lines", text_wrap("a\n\nb", 5), "a\n\nb", passed, failed)
  val () = check_str("wrap existing long lines", text_wrap("abcde\nfghij", 5), "abcde\nfghij", passed, failed)
  val () = check_str("wrap CJK width 4", text_wrap("你好世界", 4), "你好\n世界", passed, failed)
  val () = check_str("wrap CJK width 5", text_wrap("你好世界", 5), "你好\n世界", passed, failed)
  val () = check_str("wrap CJK width 3", text_wrap("你好世界", 3), "你\n好\n世\n界", passed, failed)
  val () = check_str("wrap CJK width 1", text_wrap("你好世界", 1), "你\n好\n世\n界", passed, failed)
  val () = check_str("wrap emoji", text_wrap("😀😀", 2), "😀\n😀", passed, failed)
  val () = check_str("wrap combining", text_wrap("e\314\201x", 1), "e\314\201\nx", passed, failed)
  val () = check_str("wrap ZWSP width 1", text_wrap("a\342\200\213b", 1), "a\342\200\213\nb", passed, failed)
  val () = check_str("wrap ZWSP width 2", text_wrap("a\342\200\213b", 2), "a\342\200\213b", passed, failed)
  val () = check_str("wrap invalid", text_wrap("\377\377", 1), "\357\277\275\n\357\277\275", passed, failed)
  val long_wrap_expected = str_concat(repeat_string("abcdefghij\n", 199), "abcdefghij")
  val () = check_str("wrap long", text_wrap(repeat_string("abcdefghij", 200), 10), long_wrap_expected, passed, failed)

  (* ANSI CSI/OSC stripping and sanitisation. *)
  val () = check_str("ansi SGR", text_strip_ansi("\033[31mred\033[0m"), "red", passed, failed)
  val () = check_str("ansi parameters", text_strip_ansi("\033[1;2;3mX"), "X", passed, failed)
  val () = check_str("ansi private mode", text_strip_ansi("\033[?25l"), "", passed, failed)
  val () = check_str("ansi clear", text_strip_ansi("\033[2J"), "", passed, failed)
  val () = check_str("ansi intermediate", text_strip_ansi("\033[1 q"), "", passed, failed)
  val () = check_str("ansi CSI with newline", text_strip_ansi("\033[31mred\nblue\033[0m"), "red\nblue", passed, failed)
  val () = check_str("ansi OSC BEL", text_strip_ansi("\033]0;title\007hello"), "hello", passed, failed)
  val () = check_str("ansi OSC ST", text_strip_ansi("\033]8;;https://x\033\134link\033]8;;\033\134"), "link", passed, failed)
  val () = check_str("ansi OSC UTF-8 payload", text_strip_ansi("\033]0;你好\007ok"), "ok", passed, failed)
  val () = check_str("ansi OSC unterminated", text_strip_ansi("a\033]0;title"), "a", passed, failed)
  val () = check_str("ansi CSI unterminated", text_strip_ansi("a\033[31"), "a", passed, failed)
  val () = check_str("ansi CSI malformed newline", text_strip_ansi("a\033[\nb"), "a\nb", passed, failed)
  val () = check_str("ansi lone ESC", text_strip_ansi("a\033"), "a\357\277\275", passed, failed)
  val () = check_str("ansi ESC text", text_strip_ansi("a\033c"), "a\357\277\275c", passed, failed)
  val () = check_str("ansi nested", text_strip_ansi("\033[31m\033[1mX\033[0m"), "X", passed, failed)
  val () = check_str("ansi then sanitize control", text_strip_ansi("\033[31mred\001\033[0m"), "red\357\277\275", passed, failed)
  val () = check_str("ansi then sanitize bidi", text_strip_ansi("\033[31m\342\200\216x\033[0m"), "\357\277\275x", passed, failed)
  val () = check_str("ansi then sanitize invalid", text_strip_ansi("a\377b"), "a\357\277\275b", passed, failed)

  (* Long text smoke tests and properties. *)
  val long_ansi_unit = "ab\033[31mcd\033[0m\001"
  val long_ansi = repeat_string(long_ansi_unit, 300)
  val long_ansi_expected = repeat_string("abcd\357\277\275", 300)
  val () = check_str("long strip_ansi", text_strip_ansi(long_ansi), long_ansi_expected, passed, failed)
  val long_plain = repeat_string("a", 5000)
  val () = check_int("long display width", text_display_width(long_plain), 5000, passed, failed)
  val () = check_int("long wrap length",
                     sz2i(strlen(text_wrap(long_plain, 10))),
                     5000 + 499, passed, failed)
  val () = check_str("long truncate", text_truncate_width(long_plain, 12), "aaaaaaaaaaa…", passed, failed)

  val () = println!("text tests: ", passed, " passed, ", failed, " failed")
in
  if failed > 0 then exit(1) else ()
end
