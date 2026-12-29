#include "share/atspre_staload.hats"
staload SBF = "libats/SATS/stringbuf.sats"
staload _ = "libats/DATS/stringbuf.dats"
staload JSON = "./../src/json.sats"

fun die(msg: string): void = let
  val () = print_string("FAIL: ")
  val () = print_string(msg)
  val () = print_newline()
  val _ = exit(1)
in () end

fun mk_sb(input: string): $SBF.stringbuf = let
  val sb = $SBF.stringbuf_make_nil(64)
  val _ = $SBF.stringbuf_insert_string(sb, input)
in sb end

fun sb_size(sb: !$SBF.stringbuf): int = sz2i($SBF.stringbuf_get_size(sb))

fun sb_equals_string(sb: !$SBF.stringbuf, expected: string): bool = let
  val tmp = $SBF.stringbuf_make_nil(64)
  val _ = $SBF.stringbuf_insert_string(tmp, expected)
  val n = sz2i($SBF.stringbuf_get_size(tmp))
  val m = sz2i($SBF.stringbuf_get_size(sb))
  var ok: int = 1
  var i: int = 0
  val () = (if n <> m then let val () = ok := 0 in () end else ()): void
  val () = for (i := 0; i < n && ok = 1; i := i + 1) {
    val a = $SBF.stringbuf_get_at(sb, g0int2uint_int_size(i))
    val b = $SBF.stringbuf_get_at(tmp, g0int2uint_int_size(i))
    val () = (if a <> b then let val () = ok := 0 in () end else ()): void
  }
  val res = ok = 1
  val () = $SBF.stringbuf_free(tmp)
in res end

fun check_str_eq(actual: string, expected: string, label: string): void = let
  val sb = mk_sb(actual)
  val ok = sb_equals_string(sb, expected)
  val () = $SBF.stringbuf_free(sb)
in
  if ok then () else die(label)
end

fun check_parse_once(sb: !$SBF.stringbuf, start: int, len: int,
                     expected: string, label: string): void = let
  val out = $SBF.stringbuf_make_nil(64)
  val err = $SBF.stringbuf_make_nil(64)
  val rc = $JSON.json_parse_bytes(sb, start, len, out, err)
  val ok = (rc = 0) && sb_equals_string(out, expected)
       && (sb_size(err) = 0)
  val () = $SBF.stringbuf_free(out)
  val () = $SBF.stringbuf_free(err)
in
  if ok then () else die(label)
end

fun check_parse_split(sb: !$SBF.stringbuf, start: int, len: int,
                      split: int, expected: string, label: string): void = let
  val out = $SBF.stringbuf_make_nil(64)
  val err = $SBF.stringbuf_make_nil(64)
  val rc = $JSON.json_parse_bytes_split(sb, start, len, split, out, err)
  val ok = (rc = 0) && sb_equals_string(out, expected)
       && (sb_size(err) = 0)
  val () = $SBF.stringbuf_free(out)
  val () = $SBF.stringbuf_free(err)
in
  if ok then () else die(label)
end

fun check_parse_chunked(sb: !$SBF.stringbuf, start: int, len: int,
                        chunk: int, expected: string, label: string): void = let
  val out = $SBF.stringbuf_make_nil(64)
  val err = $SBF.stringbuf_make_nil(64)
  val rc = $JSON.json_parse_bytes_chunked(sb, start, len, chunk, out, err)
  val ok = (rc = 0) && sb_equals_string(out, expected)
       && (sb_size(err) = 0)
  val () = $SBF.stringbuf_free(out)
  val () = $SBF.stringbuf_free(err)
in
  if ok then () else die(label)
end

fun check_valid_sb(sb: !$SBF.stringbuf, expected: string,
                   label: string): void = let
  val n = sb_size(sb)
  val () = check_parse_once(sb, 0, n, expected, label)
  var split: int = 0
  val () = for (split := 0; split <= n; split := split + 1) {
    val () = check_parse_split(sb, 0, n, split, expected, label)
  }
  val () = check_parse_chunked(sb, 0, n, 1, expected, label)
  var chunk: int = 2
  val () = for (chunk := 2; chunk <= n; chunk := chunk + 1) {
    val () = check_parse_chunked(sb, 0, n, chunk, expected, label)
  }
in () end

fun check_valid(input: string, expected: string, label: string): void = let
  val sb = mk_sb(input)
  val () = check_valid_sb(sb, expected, label)
  val () = $SBF.stringbuf_free(sb)
in () end

fun check_fail_once(sb: !$SBF.stringbuf, start: int, len: int,
                    label: string): void = let
  val out = $SBF.stringbuf_make_nil(64)
  val _ = $SBF.stringbuf_insert_string(out, "PRE")
  val err = $SBF.stringbuf_make_nil(64)
  val rc = $JSON.json_parse_bytes(sb, start, len, out, err)
  val ok = (rc <> 0) && sb_equals_string(out, "PRE")
       && (sb_size(err) > 0)
  val () = $SBF.stringbuf_free(out)
  val () = $SBF.stringbuf_free(err)
in
  if ok then () else die(label)
end

fun check_fail_split(sb: !$SBF.stringbuf, start: int, len: int,
                     split: int, label: string): void = let
  val out = $SBF.stringbuf_make_nil(64)
  val _ = $SBF.stringbuf_insert_string(out, "PRE")
  val err = $SBF.stringbuf_make_nil(64)
  val rc = $JSON.json_parse_bytes_split(sb, start, len, split, out, err)
  val ok = (rc <> 0) && sb_equals_string(out, "PRE")
       && (sb_size(err) > 0)
  val () = $SBF.stringbuf_free(out)
  val () = $SBF.stringbuf_free(err)
in
  if ok then () else die(label)
end

fun check_fail_chunked(sb: !$SBF.stringbuf, start: int, len: int,
                       chunk: int, label: string): void = let
  val out = $SBF.stringbuf_make_nil(64)
  val _ = $SBF.stringbuf_insert_string(out, "PRE")
  val err = $SBF.stringbuf_make_nil(64)
  val rc = $JSON.json_parse_bytes_chunked(sb, start, len, chunk, out, err)
  val ok = (rc <> 0) && sb_equals_string(out, "PRE")
       && (sb_size(err) > 0)
  val () = $SBF.stringbuf_free(out)
  val () = $SBF.stringbuf_free(err)
in
  if ok then () else die(label)
end

fun check_invalid_sb(sb: !$SBF.stringbuf, label: string): void = let
  val n = sb_size(sb)
  val () = check_fail_once(sb, 0, n, label)
  val () = check_fail_chunked(sb, 0, n, 1, label)
  var split: int = 0
  val () = for (split := 0; split <= n; split := split + 1) {
    val () = check_fail_split(sb, 0, n, split, label)
  }
in () end

fun check_invalid(input: string, label: string): void = let
  val sb = mk_sb(input)
  val () = check_invalid_sb(sb, label)
  val () = $SBF.stringbuf_free(sb)
in () end

fun make_nested_expected(n: int): string = let
  val sb = $SBF.stringbuf_make_nil(64)
  var i: int = 0
  val () = for (i := 0; i < n; i := i + 1) {
    val _ = $SBF.stringbuf_insert_char(sb,
      checkast_charNZ(int2char0(0x61), "a"))
  }
  val () = for (i := 0; i < n; i := i + 1) {
    val _ = $SBF.stringbuf_insert_char(sb,
      checkast_charNZ(int2char0(0x65), "e"))
  }
  val sp = $SBF.stringbuf_takeout_all(sb)
  val res = strptr2string(sp)
  val () = $SBF.stringbuf_free(sb)
in res end

fun test_basics(): void = let
  val () = check_valid("null", "n", "null")
  val () = check_valid("true", "t", "true")
  val () = check_valid("false", "f", "false")
  val () = check_valid("0", "d1:0", "zero")
  val () = check_valid("-0", "d2:-0", "negative zero")
  val () = check_valid("123", "d3:123", "integer")
  val () = check_valid("-123", "d4:-123", "negative integer")
  val () = check_valid("1.5", "d3:1.5", "fraction")
  val () = check_valid("-0.25", "d5:-0.25", "negative fraction")
  val () = check_valid("0.0", "d3:0.0", "zero fraction")
  val () = check_valid("1e10", "d4:1e10", "exponent")
  val () = check_valid("1E+10", "d5:1E+10", "uppercase exponent plus")
  val () = check_valid("1e-10", "d5:1e-10", "negative exponent")
  val () = check_valid("0e0", "d3:0e0", "zero exponent")
  val () = check_valid("0.0e-0", "d6:0.0e-0", "zero fraction exponent")
  val () = check_valid("123456789012345678901234567890",
                       "d30:123456789012345678901234567890", "big number")
  val () = check_valid("12345678901234567890123456789012345678901234567890",
                       "d50:12345678901234567890123456789012345678901234567890",
                       "very big number")
  val () = check_valid(" \t\r\n [ 1 , 2 ] \n", "ad1:1d1:2e", "whitespace")
  val () = check_valid("true \n", "t", "trailing whitespace literal")
  val () = check_valid("\"a\"\t", "s1:61", "trailing whitespace string")
in () end

fun test_strings(): void = let
  val () = check_valid("\"\"", "s0:", "empty string")
  val () = check_valid("\"abc\"", "s3:616263", "ascii string")
  val () = check_valid("\"\\\"\\\\\\/\\b\\f\\n\\r\\t\"",
                       "s8:225c2f080c0a0d09", "escapes")
  val () = check_valid("\"\\u0041\"", "s1:41", "unicode escape A")
  val () = check_valid("\"\\u00e9\"", "s2:c3a9", "unicode escape e-acute")
  val () = check_valid("\"\\u20ac\"", "s3:e282ac", "unicode escape euro")
  val () = check_valid("\"\\u0000\"", "s1:00", "unicode escape NUL")
  val () = check_valid("\"\\ud83d\\ude00\"", "s4:f09f9880",
                       "lowercase surrogate pair")
  val () = check_valid("\"\\uD83D\\uDE00\"", "s4:f09f9880",
                       "uppercase surrogate pair")
  val () = check_valid("\"é\"", "s2:c3a9", "raw UTF-8 2-byte")
  val () = check_valid("\"€\"", "s3:e282ac", "raw UTF-8 3-byte")
  val () = check_valid("\"😀\"", "s4:f09f9880", "raw UTF-8 4-byte")
  val () = check_valid("\"a\\/b\"", "s3:612f62", "escaped slash")
  val () = check_valid("\"\\u007f\"", "s1:7f", "unicode DEL")
in () end

fun test_containers(): void = let
  val () = check_valid("[]", "ae", "empty array")
  val () = check_valid("{}", "oe", "empty object")
  val () = check_valid("[1,2,3]", "ad1:1d1:2d1:3e", "array")
  val () = check_valid("[null,true,false]", "antfe", "array literals")
  val () = check_valid("[[],{}]", "aaeoee", "nested containers")
  val () = check_valid("{\"a\":1}", "os1:61d1:1e", "object")
  val () = check_valid("{\"a\":1,\"a\":2}",
                       "os1:61d1:1s1:61d1:2e", "duplicate keys")
  val () = check_valid("{\"b\":[true,null],\"a\":\"x\"}",
                       "os1:62atnes1:61s1:78e", "object order")
  val () = check_valid("{\"\\u0061\":1}", "os1:61d1:1e", "escaped key")
  val () = check_valid("{\"a\":{\"b\":[]}}",
                       "os1:61os1:62aeee", "nested object")
  val () = check_valid("[{\"a\":1},{\"b\":2}]",
                       "aos1:61d1:1eos1:62d1:2ee", "array of objects")
in () end

fun test_raw_bytes(): void = let
  val () = check_valid("\"\x7F\"", "s1:7f", "raw DEL in string")
  val () = check_valid("\"\xC2\xA9\"", "s2:c2a9", "raw 2-byte sequence")
  val () = check_valid("\"\xE2\x82\xAC\"", "s3:e282ac", "raw 3-byte sequence")
  val () = check_valid("\"\xF0\x9F\x98\x80\"", "s4:f09f9880",
                       "raw 4-byte sequence")
in () end

fun test_depth(): void = let
  val ok_sb = $SBF.stringbuf_make_nil(512)
  var i: int = 0
  val () = for (i := 0; i < 128; i := i + 1) {
    val _ = $SBF.stringbuf_insert_char(ok_sb,
      checkast_charNZ(int2char0(0x5B), "["))
  }
  val () = for (i := 0; i < 128; i := i + 1) {
    val _ = $SBF.stringbuf_insert_char(ok_sb,
      checkast_charNZ(int2char0(0x5D), "]"))
  }
  val expected = make_nested_expected(128)
  val () = check_valid_sb(ok_sb, expected, "depth 128 allowed")
  val () = $SBF.stringbuf_free(ok_sb)

  val bad_sb = $SBF.stringbuf_make_nil(512)
  val () = for (i := 0; i < 129; i := i + 1) {
    val _ = $SBF.stringbuf_insert_char(bad_sb,
      checkast_charNZ(int2char0(0x5B), "["))
  }
  val () = for (i := 0; i < 129; i := i + 1) {
    val _ = $SBF.stringbuf_insert_char(bad_sb,
      checkast_charNZ(int2char0(0x5D), "]"))
  }
  val () = check_invalid_sb(bad_sb, "depth 129 rejected")
  val () = $SBF.stringbuf_free(bad_sb)
in () end

fun test_malformed(): void = let
  val () = check_invalid("", "empty input")
  val () = check_invalid("   \t\r\n", "whitespace only")
  val () = check_invalid("tru", "truncated true")
  val () = check_invalid("fals", "truncated false")
  val () = check_invalid("nul", "truncated null")
  val () = check_invalid("trux", "bad true")
  val () = check_invalid("falsx", "bad false")
  val () = check_invalid("nullx", "bad null")
  val () = check_invalid("true false", "two literals")
  val () = check_invalid("{} []", "two containers")
  val () = check_invalid("1 2", "two numbers")
  val () = check_invalid("1x", "number suffix")
  val () = check_invalid("\"a\"b", "string suffix")
  val () = check_invalid("true\nfalse", "literal newline trailing")

  val () = check_invalid("01", "leading zero")
  val () = check_invalid("00", "double zero")
  val () = check_invalid("-01", "negative leading zero")
  val () = check_invalid("+1", "leading plus")
  val () = check_invalid(".5", "leading dot")
  val () = check_invalid("1.", "trailing dot")
  val () = check_invalid("1e", "exponent without digits")
  val () = check_invalid("1e+", "exponent plus without digits")
  val () = check_invalid("1e-", "exponent minus without digits")
  val () = check_invalid("-", "lone minus")
  val () = check_invalid("--1", "double minus")
  val () = check_invalid("1..2", "two dots")
  val () = check_invalid("1e1e1", "two exponents")
  val () = check_invalid("NaN", "NaN")
  val () = check_invalid("Infinity", "Infinity")
  val () = check_invalid("-Infinity", "negative Infinity")
  val () = check_invalid("0x10", "hex number")
  val () = check_invalid("1e++2", "double exponent sign")
  val () = check_invalid("1_000", "underscore number")
  val () = check_invalid("1e1.2", "fractional exponent")
  val () = check_invalid("-.5", "minus dot")
  val () = check_invalid("-0.", "negative trailing dot")

  val () = check_invalid("[", "open array")
  val () = check_invalid("{", "open object")
  val () = check_invalid("[1", "unclosed array")
  val () = check_invalid("[1,", "unclosed array comma")
  val () = check_invalid("[1,2", "unclosed array values")
  val () = check_invalid("{\"a\"", "unclosed object key")
  val () = check_invalid("{\"a\":", "unclosed object colon")
  val () = check_invalid("{\"a\":1", "unclosed object value")
  val () = check_invalid("{\"a\":1,", "unclosed object comma")
  val () = check_invalid("[1 2]", "array missing comma")
  val () = check_invalid("[1,,2]", "array double comma")
  val () = check_invalid("[,1]", "array leading comma")
  val () = check_invalid("[1,]", "array trailing comma")
  val () = check_invalid("{,}", "object leading comma")
  val () = check_invalid("{\"a\":1,}", "object trailing comma")
  val () = check_invalid("{\"a\" 1}", "object missing colon")
  val () = check_invalid("{\"a\":}", "object missing value")
  val () = check_invalid("{1:2}", "object numeric key")
  val () = check_invalid("{\"a\":1 \"b\":2}", "object missing comma")
  val () = check_invalid("{\"a\":1,,\"b\":2}", "object double comma")
  val () = check_invalid("]", "extra bracket")
  val () = check_invalid("}", "extra brace")
  val () = check_invalid("[,]", "only comma array")
  val () = check_invalid("{]}", "mismatched braces")
  val () = check_invalid("{\"a\"}", "object key without value")

  val () = check_invalid("\"abc", "unterminated string")
  val () = check_invalid("\"abc\\", "unterminated escape")
  val () = check_invalid("\"\\x\"", "bad escape")
  val () = check_invalid("\"\\u12\"", "short unicode escape")
  val () = check_invalid("\"\\u12g4\"", "bad hex unicode escape")
  val () = check_invalid("\"\\uD800\"", "lone high surrogate")
  val () = check_invalid("\"\\uDC00\"", "lone low surrogate")
  val () = check_invalid("\"\\ud83d\"", "high surrogate at EOF")
  val () = check_invalid("\"\\ud83d\\ud83d\"", "two high surrogates")
  val () = check_invalid("\"\\ud83d\\u0041\"", "high surrogate non-low")
  val () = check_invalid("\"\\ud83dX\"", "high surrogate no escape")
  val () = check_invalid("\"\\ud83d\\x\"", "high surrogate bad escape")
  val () = check_invalid("\"a\nb\"", "raw newline in string")
  val () = check_invalid("\"a\tb\"", "raw tab in string")
  val () = check_invalid("\"a\rb\"", "raw CR in string")
  val () = check_invalid("\f1", "form feed outside string")
  val () = check_invalid("\v1", "vertical tab outside string")
in () end

fun test_bad_utf8_and_controls(): void = let
  val () = check_invalid("\"a\x01b\"", "control 0x01")
  val () = check_invalid("\"a\x08b\"", "control 0x08")
  val () = check_invalid("\"a\x0Ab\"", "control 0x0A")
  val () = check_invalid("\"a\x0Db\"", "control 0x0D")
  val () = check_invalid("\"a\x1Fb\"", "control 0x1F")

  val () = check_invalid("\"\xC0\x80\"", "overlong C0 80")
  val () = check_invalid("\"\xC1\xBF\"", "overlong C1 BF")
  val () = check_invalid("\"\xE0\x80\xAF\"", "overlong E0 80 AF")
  val () = check_invalid("\"\xED\xA0\x80\"", "surrogate ED A0 80")
  val () = check_invalid("\"\xED\xBF\xBF\"", "surrogate ED BF BF")
  val () = check_invalid("\"\xF0\x80\x80\xAF\"", "overlong F0 80 80 AF")
  val () = check_invalid("\"\xF4\x90\x80\x80\"", "out of range F4 90 80 80")
  val () = check_invalid("\"\xF5\x80\x80\x80\"", "invalid lead F5")
  val () = check_invalid("\"\x80\"", "bare continuation")
  val () = check_invalid("\"\xC2\"", "truncated 2-byte")
  val () = check_invalid("\"\xE2\x82\"", "truncated 3-byte")
  val () = check_invalid("\"\xF0\x9F\x98\"", "truncated 4-byte")

  val () = check_invalid("\xC0\x80", "overlong outside string")
  val () = check_invalid("\xED\xA0\x80", "surrogate outside string")
  val () = check_invalid("\xF4\x90\x80\x80", "out of range outside string")
  val () = check_invalid("\x80", "bare continuation outside string")
  val () = check_invalid("\xC2", "truncated 2-byte outside string")
  val () = check_invalid("\xE2\x82", "truncated 3-byte outside string")
  val () = check_invalid("\xF0\x9F\x98", "truncated 4-byte outside string")
  val () = check_invalid("\xC3\xA9", "valid UTF-8 outside string")
  val () = check_invalid("null\xC3\xA9", "valid UTF-8 trailing")
  val () = check_invalid("\xC3\xA9null", "valid UTF-8 before value")
in () end

fun test_hex(): void = let
  val () = check_str_eq($JSON.json_hex_string(""), "", "hex empty")
  val () = check_str_eq($JSON.json_hex_string("A"), "41", "hex A")
  val () = check_str_eq($JSON.json_hex_string("hello"), "68656c6c6f",
                        "hex hello")
  val () = check_str_eq($JSON.json_hex_string("é"), "c3a9", "hex UTF-8")
  val () = check_str_eq($JSON.json_hex_string("😀"), "f09f9880",
                        "hex emoji")

  val sb = mk_sb("AZ\x01\xFF")
  val () = check_str_eq($JSON.json_hex_buf(sb, 0, 4), "415a01ff",
                        "hex buf all")
  val () = check_str_eq($JSON.json_hex_buf(sb, 1, 2), "5a01",
                        "hex buf subset")
  val () = check_str_eq($JSON.json_hex_buf(sb, ~5, 2), "415a",
                        "hex buf clamp start")
  val () = check_str_eq($JSON.json_hex_buf(sb, 100, 5), "",
                        "hex buf beyond end")
  val () = check_str_eq($JSON.json_hex_buf(sb, 0, ~1), "",
                        "hex buf negative len")
  val () = check_str_eq($JSON.json_hex_buf(sb, 2, 0), "",
                        "hex buf zero len")
  val () = $SBF.stringbuf_free(sb)
in () end

fun test_ranges(): void = let
  val sb = mk_sb("xx 123 yy")
  val out = $SBF.stringbuf_make_nil(64)
  val _ = $SBF.stringbuf_insert_string(out, "PRE")
  val err = $SBF.stringbuf_make_nil(64)
  val rc = $JSON.json_parse_bytes(sb, 3, 3, out, err)
  val ok = (rc = 0) && sb_equals_string(out, "PREd3:123")
       && (sb_size(err) = 0)
  val () = if ok then () else die("range parse")
  val () = $SBF.stringbuf_free(out)
  val () = $SBF.stringbuf_free(err)

  val out2 = $SBF.stringbuf_make_nil(64)
  val err2 = $SBF.stringbuf_make_nil(64)
  val rc2 = $JSON.json_parse_bytes(sb, ~1, 2, out2, err2)
  val ok2 = (rc2 <> 0) && (sb_size(out2) = 0) && (sb_size(err2) > 0)
  val () = if ok2 then () else die("negative start")
  val () = $SBF.stringbuf_free(out2)
  val () = $SBF.stringbuf_free(err2)

  val out3 = $SBF.stringbuf_make_nil(64)
  val err3 = $SBF.stringbuf_make_nil(64)
  val rc3 = $JSON.json_parse_bytes(sb, 5, 100, out3, err3)
  val ok3 = (rc3 <> 0) && (sb_size(out3) = 0) && (sb_size(err3) > 0)
  val () = if ok3 then () else die("range too long")
  val () = $SBF.stringbuf_free(out3)
  val () = $SBF.stringbuf_free(err3)

  val out4 = $SBF.stringbuf_make_nil(64)
  val err4 = $SBF.stringbuf_make_nil(64)
  val rc4 = $JSON.json_parse_bytes_split(sb, 3, 3, 4, out4, err4)
  val ok4 = (rc4 <> 0) && (sb_size(out4) = 0) && (sb_size(err4) > 0)
  val () = if ok4 then () else die("invalid split")
  val () = $SBF.stringbuf_free(out4)
  val () = $SBF.stringbuf_free(err4)
  val () = $SBF.stringbuf_free(sb)
in () end

fun test_fileref(): void = let
  val path = "/tmp/skein-ats-json-test.json"
  val fw = fileref_open_exn(path, file_mode_w)
  val () = fileref_puts(fw, "{\"a\":[1,true,null,\"x\"]}")
  val () = fileref_close(fw)

  val fr = fileref_open_exn(path, file_mode_r)
  val out = $SBF.stringbuf_make_nil(64)
  val err = $SBF.stringbuf_make_nil(64)
  val rc = $JSON.json_parse_fileref(fr, out, err)
  val () = fileref_close(fr)
  val ok = (rc = 0) && sb_equals_string(out, "os1:61ad1:1tns1:78ee")
       && (sb_size(err) = 0)
  val () = if ok then () else die("fileref valid")
  val () = $SBF.stringbuf_free(out)
  val () = $SBF.stringbuf_free(err)

  val fw2 = fileref_open_exn(path, file_mode_w)
  val () = fileref_puts(fw2, "{\"a\":}")
  val () = fileref_close(fw2)

  val fr2 = fileref_open_exn(path, file_mode_r)
  val out2 = $SBF.stringbuf_make_nil(64)
  val err2 = $SBF.stringbuf_make_nil(64)
  val rc2 = $JSON.json_parse_fileref(fr2, out2, err2)
  val () = fileref_close(fr2)
  val ok2 = (rc2 <> 0) && (sb_size(out2) = 0) && (sb_size(err2) > 0)
  val () = if ok2 then () else die("fileref invalid")
  val () = $SBF.stringbuf_free(out2)
  val () = $SBF.stringbuf_free(err2)

  (* A NUL byte inside a string is an unescaped control character. *)
  val fw3 = fileref_open_exn(path, file_mode_w)
  val () = fileref_putc_int(fw3, 0x22)
  val () = fileref_putc_int(fw3, 0x61)
  val () = fileref_putc_int(fw3, 0x00)
  val () = fileref_putc_int(fw3, 0x62)
  val () = fileref_putc_int(fw3, 0x22)
  val () = fileref_close(fw3)

  val fr3 = fileref_open_exn(path, file_mode_r)
  val out3 = $SBF.stringbuf_make_nil(64)
  val err3 = $SBF.stringbuf_make_nil(64)
  val rc3 = $JSON.json_parse_fileref(fr3, out3, err3)
  val () = fileref_close(fr3)
  val ok3 = (rc3 <> 0) && (sb_size(out3) = 0) && (sb_size(err3) > 0)
  val () = if ok3 then () else die("fileref NUL control")
  val () = $SBF.stringbuf_free(out3)
  val () = $SBF.stringbuf_free(err3)
in () end

fun run_all(): void = let
  val () = test_basics()
  val () = test_strings()
  val () = test_containers()
  val () = test_raw_bytes()
  val () = test_depth()
  val () = test_malformed()
  val () = test_bad_utf8_and_controls()
  val () = test_hex()
  val () = test_ranges()
  val () = test_fileref()
in () end

implement main0(): void = let
  val () = run_all()
  val () = print_string("json_test: all tests passed")
  val () = print_newline()
in () end
