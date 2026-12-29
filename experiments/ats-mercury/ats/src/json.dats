#define ATS_DYNLOADFLAG 0
#include "share/atspre_staload.hats"
staload SBF = "libats/SATS/stringbuf.sats"
staload _ = "libats/DATS/stringbuf.dats"
staload "./json.sats"

(* Parser modes. The parser is a byte-at-a-time state machine; all state
   needed across feed calls is stored in [pstate]. *)
#define M_ROOT_START 0
#define M_ROOT_DONE 1
#define M_ARRAY_FIRST 2
#define M_ARRAY_VALUE 3
#define M_ARRAY_AFTER 4
#define M_OBJECT_FIRST 5
#define M_OBJECT_KEY 6
#define M_OBJECT_COLON 7
#define M_OBJECT_VALUE 8
#define M_OBJECT_AFTER 9
#define M_STRING 10
#define M_STRING_ESC 11
#define M_STRING_U 12
#define M_STRING_SURR_BS 13
#define M_STRING_SURR_U 14
#define M_STRING_SURR_HEX 15
#define M_NUMBER 16
#define M_LITERAL 17
#define M_UTF8_OUT 18

(* Number grammar sub-states. *)
#define N_MINUS 0
#define N_ZERO 1
#define N_INT 2
#define N_DOT 3
#define N_FRAC 4
#define N_EXP 5
#define N_EXP_SIGN 6
#define N_EXP_DIGITS 7

(* Literal kinds. *)
#define L_TRUE 0
#define L_FALSE 1
#define L_NULL 2

(* Error codes. *)
#define E_UTF8 1
#define E_STRING_CTRL 2
#define E_ESCAPE 3
#define E_UNICODE 4
#define E_SURROGATE 5
#define E_NUMBER 6
#define E_TRAILING 7
#define E_EXPECTED 8
#define E_DEPTH 9
#define E_EOF 10
#define E_LITERAL 11

#define MAX_DEPTH 128

typedef pstate = @{
  mode = ref(int)
, depth = ref(int)
, stack = arrayref(int, MAX_DEPTH)
, pos = ref(int)
, fail = ref(int)
, fail_pos = ref(int)
, str_key = ref(int)
, str_len = ref(int)
, hex_count = ref(int)
, hex_val = ref(int)
, surr_high = ref(int)
, num_state = ref(int)
, lit_kind = ref(int)
, lit_idx = ref(int)
, u8_need = ref(int)
, u8_lo = ref(int)
, u8_hi = ref(int)
, u8_err = ref(int)
, u8_err_pos = ref(int)
}

fun pnew(): pstate = let
  val r_mode = ref_make_elt<int>(M_ROOT_START)
  val r_depth = ref_make_elt<int>(0)
  val st_stack = arrayref_make_elt<int>(i2sz(MAX_DEPTH), 0)
  val r_pos = ref_make_elt<int>(0)
  val r_fail = ref_make_elt<int>(0)
  val r_fail_pos = ref_make_elt<int>(0)
  val r_str_key = ref_make_elt<int>(0)
  val r_str_len = ref_make_elt<int>(0)
  val r_hex_count = ref_make_elt<int>(0)
  val r_hex_val = ref_make_elt<int>(0)
  val r_surr_high = ref_make_elt<int>(0)
  val r_num_state = ref_make_elt<int>(0)
  val r_lit_kind = ref_make_elt<int>(0)
  val r_lit_idx = ref_make_elt<int>(0)
  val r_u8_need = ref_make_elt<int>(0)
  val r_u8_lo = ref_make_elt<int>(0)
  val r_u8_hi = ref_make_elt<int>(0)
  val r_u8_err = ref_make_elt<int>(0)
  val r_u8_err_pos = ref_make_elt<int>(0)
in
  @{
    mode = r_mode
  , depth = r_depth
  , stack = st_stack
  , pos = r_pos
  , fail = r_fail
  , fail_pos = r_fail_pos
  , str_key = r_str_key
  , str_len = r_str_len
  , hex_count = r_hex_count
  , hex_val = r_hex_val
  , surr_high = r_surr_high
  , num_state = r_num_state
  , lit_kind = r_lit_kind
  , lit_idx = r_lit_idx
  , u8_need = r_u8_need
  , u8_lo = r_u8_lo
  , u8_hi = r_u8_hi
  , u8_err = r_u8_err
  , u8_err_pos = r_u8_err_pos
  }
end

fun set_fail(p: pstate, code: int, at: int): void = let
  val cur = ref_get_elt(p.fail)
in
  if cur = 0 then let
    val () = ref_set_elt(p.fail, code)
    val () = ref_set_elt(p.fail_pos, at)
  in () end
  else ()
end

fun put_byte(sb: !$SBF.stringbuf, b: int): void = let
  val c = checkast_charNZ(int2char0(b), "json: zero output byte")
  val _ = $SBF.stringbuf_insert_char(sb, c)
in () end

fun hex_digit_char(n: int): charNZ = let
  val code: int = (if n < 10 then 48 + n else 87 + n): int
in
  checkast_charNZ(int2char0(code), "json: hex digit")
end

fun append_hex_byte_plain(sb: !$SBF.stringbuf, b: int): void = let
  val hi = b / 16
  val lo = b % 16
  val _ = $SBF.stringbuf_insert_char(sb, hex_digit_char(hi))
  val _ = $SBF.stringbuf_insert_char(sb, hex_digit_char(lo))
in () end

fun append_hex_byte(p: pstate, sb: !$SBF.stringbuf, b: int): void = let
  val () = append_hex_byte_plain(sb, b)
  val n = ref_get_elt(p.str_len)
  val () = ref_set_elt(p.str_len, n + 1)
in () end

fun append_utf8_cp(p: pstate, sb: !$SBF.stringbuf, cp: int): void =
  if cp <= 0x7F then
    append_hex_byte(p, sb, cp)
  else if cp <= 0x7FF then let
    val b1 = 0xC0 + (cp / 64)
    val b2 = 0x80 + (cp % 64)
  in
    append_hex_byte(p, sb, b1);
    append_hex_byte(p, sb, b2)
  end
  else if cp <= 0xFFFF then let
    val b1 = 0xE0 + (cp / 4096)
    val b2 = 0x80 + ((cp / 64) % 64)
    val b3 = 0x80 + (cp % 64)
  in
    append_hex_byte(p, sb, b1);
    append_hex_byte(p, sb, b2);
    append_hex_byte(p, sb, b3)
  end
  else let
    val b1 = 0xF0 + (cp / 262144)
    val b2 = 0x80 + ((cp / 4096) % 64)
    val b3 = 0x80 + ((cp / 64) % 64)
    val b4 = 0x80 + (cp % 64)
  in
    append_hex_byte(p, sb, b1);
    append_hex_byte(p, sb, b2);
    append_hex_byte(p, sb, b3);
    append_hex_byte(p, sb, b4)
  end

fun copy_sbuf(dst: !$SBF.stringbuf, src: !$SBF.stringbuf,
              start: int, count: int): void = let
  var i: int = start
in
  for (i := start; i < start + count; i := i + 1) {
    val b = $SBF.stringbuf_get_at(src, g0int2uint_int_size(i))
    val () = put_byte(dst, b)
  }
end

fun append_sbuf(dst: !$SBF.stringbuf, src: !$SBF.stringbuf): void = let
  val n = sz2i($SBF.stringbuf_get_size(src))
in
  copy_sbuf(dst, src, 0, n)
end

fun sbuf_to_string(sb: !$SBF.stringbuf): string = let
  val sp = $SBF.stringbuf_takeout_all(sb)
in
  strptr2string(sp)
end

fun flush_number(p: pstate, out: !$SBF.stringbuf,
                 num: !$SBF.stringbuf): void = let
  val n = sz2i($SBF.stringbuf_get_size(num))
  val _ = $SBF.stringbuf_insert_string(out, "d")
  val _ = $SBF.stringbuf_insert_int(out, n)
  val _ = $SBF.stringbuf_insert_string(out, ":")
  val () = copy_sbuf(out, num, 0, n)
  val () = $SBF.stringbuf_remove_all(num)
in () end

fun flush_string(p: pstate, out: !$SBF.stringbuf,
                 hex: !$SBF.stringbuf): void = let
  val n = ref_get_elt(p.str_len)
  val hn = sz2i($SBF.stringbuf_get_size(hex))
  val _ = $SBF.stringbuf_insert_string(out, "s")
  val _ = $SBF.stringbuf_insert_int(out, n)
  val _ = $SBF.stringbuf_insert_string(out, ":")
  val () = copy_sbuf(out, hex, 0, hn)
  val () = $SBF.stringbuf_remove_all(hex)
  val () = ref_set_elt(p.str_len, 0)
in () end

fun complete_value(p: pstate): void = let
  val depth = ref_get_elt(p.depth)
in
  if depth <= 0 then
    ref_set_elt(p.mode, M_ROOT_DONE)
  else let
    val idx = checkast_gintBtw(depth - 1, 0, MAX_DEPTH, "json stack index")
    val top = arrayref_get_at_gint(p.stack, idx)
  in
    if top = 1 then ref_set_elt(p.mode, M_ARRAY_AFTER)
    else ref_set_elt(p.mode, M_OBJECT_AFTER)
  end
end

fun open_container(p: pstate, kind: int, at: int,
                    out: !$SBF.stringbuf): int = let
  val depth = ref_get_elt(p.depth)
in
  if depth >= MAX_DEPTH then let
    val () = set_fail(p, E_DEPTH, at)
  in 1 end
  else let
    val idx = checkast_gintBtw(depth, 0, MAX_DEPTH, "json stack index")
    val () = arrayref_set_at_gint(p.stack, idx, kind)
    val () = ref_set_elt(p.depth, depth + 1)
    val () = ref_set_elt(p.mode,
               (if kind = 1 then M_ARRAY_FIRST else M_OBJECT_FIRST): int)
    val _ = $SBF.stringbuf_insert_string(out,
               (if kind = 1 then "a" else "o"): string)
  in 0 end
end

fun close_container(p: pstate, kind: int, at: int,
                     out: !$SBF.stringbuf): int = let
  val depth = ref_get_elt(p.depth)
in
  if depth <= 0 then let
    val () = set_fail(p, E_EXPECTED, at)
  in 1 end
  else let
    val idx = checkast_gintBtw(depth - 1, 0, MAX_DEPTH, "json stack index")
    val top = arrayref_get_at_gint(p.stack, idx)
  in
    if top <> kind then let
      val () = set_fail(p, E_EXPECTED, at)
    in 1 end
    else let
      val () = ref_set_elt(p.depth, depth - 1)
      val _ = $SBF.stringbuf_insert_string(out, "e")
      val () = complete_value(p)
    in 0 end
  end
end

fun start_string(p: pstate, is_key: int, hex: !$SBF.stringbuf): void = let
  val () = ref_set_elt(p.str_key, is_key)
  val () = ref_set_elt(p.str_len, 0)
  val () = ref_set_elt(p.hex_count, 0)
  val () = ref_set_elt(p.hex_val, 0)
  val () = ref_set_elt(p.surr_high, 0)
  val () = $SBF.stringbuf_remove_all(hex)
  val () = ref_set_elt(p.mode, M_STRING)
in () end

fun start_utf8_out(p: pstate, b: int, err_code: int, at: int): int =
  if b >= 0xC2 && b <= 0xDF then let
    val () = ref_set_elt(p.u8_need, 1)
    val () = ref_set_elt(p.u8_lo, 0x80)
    val () = ref_set_elt(p.u8_hi, 0xBF)
    val () = ref_set_elt(p.u8_err, err_code)
    val () = ref_set_elt(p.u8_err_pos, at)
    val () = ref_set_elt(p.mode, M_UTF8_OUT)
  in 0 end
  else if b = 0xE0 then let
    val () = ref_set_elt(p.u8_need, 2)
    val () = ref_set_elt(p.u8_lo, 0xA0)
    val () = ref_set_elt(p.u8_hi, 0xBF)
    val () = ref_set_elt(p.u8_err, err_code)
    val () = ref_set_elt(p.u8_err_pos, at)
    val () = ref_set_elt(p.mode, M_UTF8_OUT)
  in 0 end
  else if (b >= 0xE1 && b <= 0xEC) || b = 0xEE || b = 0xEF then let
    val () = ref_set_elt(p.u8_need, 2)
    val () = ref_set_elt(p.u8_lo, 0x80)
    val () = ref_set_elt(p.u8_hi, 0xBF)
    val () = ref_set_elt(p.u8_err, err_code)
    val () = ref_set_elt(p.u8_err_pos, at)
    val () = ref_set_elt(p.mode, M_UTF8_OUT)
  in 0 end
  else if b = 0xED then let
    val () = ref_set_elt(p.u8_need, 2)
    val () = ref_set_elt(p.u8_lo, 0x80)
    val () = ref_set_elt(p.u8_hi, 0x9F)
    val () = ref_set_elt(p.u8_err, err_code)
    val () = ref_set_elt(p.u8_err_pos, at)
    val () = ref_set_elt(p.mode, M_UTF8_OUT)
  in 0 end
  else if b = 0xF0 then let
    val () = ref_set_elt(p.u8_need, 3)
    val () = ref_set_elt(p.u8_lo, 0x90)
    val () = ref_set_elt(p.u8_hi, 0xBF)
    val () = ref_set_elt(p.u8_err, err_code)
    val () = ref_set_elt(p.u8_err_pos, at)
    val () = ref_set_elt(p.mode, M_UTF8_OUT)
  in 0 end
  else if b >= 0xF1 && b <= 0xF3 then let
    val () = ref_set_elt(p.u8_need, 3)
    val () = ref_set_elt(p.u8_lo, 0x80)
    val () = ref_set_elt(p.u8_hi, 0xBF)
    val () = ref_set_elt(p.u8_err, err_code)
    val () = ref_set_elt(p.u8_err_pos, at)
    val () = ref_set_elt(p.mode, M_UTF8_OUT)
  in 0 end
  else if b = 0xF4 then let
    val () = ref_set_elt(p.u8_need, 3)
    val () = ref_set_elt(p.u8_lo, 0x80)
    val () = ref_set_elt(p.u8_hi, 0x8F)
    val () = ref_set_elt(p.u8_err, err_code)
    val () = ref_set_elt(p.u8_err_pos, at)
    val () = ref_set_elt(p.mode, M_UTF8_OUT)
  in 0 end
  else let
    val () = set_fail(p, E_UTF8, at)
  in 1 end

fun start_utf8_in_string(p: pstate, b: int, hex: !$SBF.stringbuf,
                         at: int): int =
  if b >= 0xC2 && b <= 0xDF then let
    val () = append_hex_byte(p, hex, b)
    val () = ref_set_elt(p.u8_need, 1)
    val () = ref_set_elt(p.u8_lo, 0x80)
    val () = ref_set_elt(p.u8_hi, 0xBF)
  in 0 end
  else if b = 0xE0 then let
    val () = append_hex_byte(p, hex, b)
    val () = ref_set_elt(p.u8_need, 2)
    val () = ref_set_elt(p.u8_lo, 0xA0)
    val () = ref_set_elt(p.u8_hi, 0xBF)
  in 0 end
  else if (b >= 0xE1 && b <= 0xEC) || b = 0xEE || b = 0xEF then let
    val () = append_hex_byte(p, hex, b)
    val () = ref_set_elt(p.u8_need, 2)
    val () = ref_set_elt(p.u8_lo, 0x80)
    val () = ref_set_elt(p.u8_hi, 0xBF)
  in 0 end
  else if b = 0xED then let
    val () = append_hex_byte(p, hex, b)
    val () = ref_set_elt(p.u8_need, 2)
    val () = ref_set_elt(p.u8_lo, 0x80)
    val () = ref_set_elt(p.u8_hi, 0x9F)
  in 0 end
  else if b = 0xF0 then let
    val () = append_hex_byte(p, hex, b)
    val () = ref_set_elt(p.u8_need, 3)
    val () = ref_set_elt(p.u8_lo, 0x90)
    val () = ref_set_elt(p.u8_hi, 0xBF)
  in 0 end
  else if b >= 0xF1 && b <= 0xF3 then let
    val () = append_hex_byte(p, hex, b)
    val () = ref_set_elt(p.u8_need, 3)
    val () = ref_set_elt(p.u8_lo, 0x80)
    val () = ref_set_elt(p.u8_hi, 0xBF)
  in 0 end
  else if b = 0xF4 then let
    val () = append_hex_byte(p, hex, b)
    val () = ref_set_elt(p.u8_need, 3)
    val () = ref_set_elt(p.u8_lo, 0x80)
    val () = ref_set_elt(p.u8_hi, 0x8F)
  in 0 end
  else let
    val () = set_fail(p, E_UTF8, at)
  in 1 end

fun hex_value(b: int): int =
  if b >= 0x30 && b <= 0x39 then b - 0x30
  else if b >= 0x61 && b <= 0x66 then b - 0x61 + 10
  else if b >= 0x41 && b <= 0x46 then b - 0x41 + 10
  else ~1

fun is_ws(b: int): bool =
  b = 0x20 || b = 0x09 || b = 0x0A || b = 0x0D

fun start_value(p: pstate, b: int, out: !$SBF.stringbuf,
                num: !$SBF.stringbuf, hex: !$SBF.stringbuf,
                at: int): int =
  if b = 0x2D then let
    val () = ref_set_elt(p.mode, M_NUMBER)
    val () = ref_set_elt(p.num_state, N_MINUS)
    val () = put_byte(num, b)
  in 0 end
  else if b = 0x30 then let
    val () = ref_set_elt(p.mode, M_NUMBER)
    val () = ref_set_elt(p.num_state, N_ZERO)
    val () = put_byte(num, b)
  in 0 end
  else if b >= 0x31 && b <= 0x39 then let
    val () = ref_set_elt(p.mode, M_NUMBER)
    val () = ref_set_elt(p.num_state, N_INT)
    val () = put_byte(num, b)
  in 0 end
  else if b = 0x22 then let
    val () = start_string(p, 0, hex)
  in 0 end
  else if b = 0x74 then let
    val () = ref_set_elt(p.mode, M_LITERAL)
    val () = ref_set_elt(p.lit_kind, L_TRUE)
    val () = ref_set_elt(p.lit_idx, 1)
  in 0 end
  else if b = 0x66 then let
    val () = ref_set_elt(p.mode, M_LITERAL)
    val () = ref_set_elt(p.lit_kind, L_FALSE)
    val () = ref_set_elt(p.lit_idx, 1)
  in 0 end
  else if b = 0x6E then let
    val () = ref_set_elt(p.mode, M_LITERAL)
    val () = ref_set_elt(p.lit_kind, L_NULL)
    val () = ref_set_elt(p.lit_idx, 1)
  in 0 end
  else if b = 0x5B then
    open_container(p, 1, at, out)
  else if b = 0x7B then
    open_container(p, 2, at, out)
  else if b >= 0x80 then
    start_utf8_out(p, b, E_EXPECTED, at)
  else let
    val () = set_fail(p, E_EXPECTED, at)
  in 1 end

fun lit_char(kind: int, idx: int): int =
  if kind = L_TRUE then
    (if idx = 1 then 0x72 else if idx = 2 then 0x75 else 0x65)
  else if kind = L_FALSE then
    (if idx = 1 then 0x61
     else if idx = 2 then 0x6C
     else if idx = 3 then 0x73
     else 0x65)
  else
    (if idx = 1 then 0x75 else if idx = 2 then 0x6C else 0x6C)

fun lit_len(kind: int): int =
  if kind = L_TRUE then 4
  else if kind = L_FALSE then 5
  else 4

fun dispatch_byte(p: pstate, b: int, out: !$SBF.stringbuf,
                  num: !$SBF.stringbuf, hex: !$SBF.stringbuf,
                  at: int): int = let
  val u8need = ref_get_elt(p.u8_need)
in
  if u8need > 0 then let
    val lo = ref_get_elt(p.u8_lo)
    val hi = ref_get_elt(p.u8_hi)
    val mode = ref_get_elt(p.mode)
  in
    if b < lo || b > hi then let
      val () = set_fail(p, E_UTF8, at)
    in 1 end
    else let
      val () =
        if mode = M_STRING then append_hex_byte(p, hex, b) else ()
      val need2 = u8need - 1
      val () = ref_set_elt(p.u8_need, need2)
    in
      if need2 = 0 then
        if mode = M_UTF8_OUT then let
          val code = ref_get_elt(p.u8_err)
          val at0 = ref_get_elt(p.u8_err_pos)
          val () = set_fail(p, code, at0)
        in 1 end
        else 0
      else let
        val () = ref_set_elt(p.u8_lo, 0x80)
        val () = ref_set_elt(p.u8_hi, 0xBF)
      in 0 end
    end
  end
  else let
    val mode = ref_get_elt(p.mode)
  in
    if mode = M_STRING then
      if b = 0x22 then let
        val key = ref_get_elt(p.str_key)
        val () = flush_string(p, out, hex)
        val () =
          if key = 1 then ref_set_elt(p.mode, M_OBJECT_COLON)
          else complete_value(p)
      in 0 end
      else if b = 0x5C then let
        val () = ref_set_elt(p.mode, M_STRING_ESC)
      in 0 end
      else if b < 0x20 then let
        val () = set_fail(p, E_STRING_CTRL, at)
      in 1 end
      else if b >= 0x80 then
        start_utf8_in_string(p, b, hex, at)
      else let
        val () = append_hex_byte(p, hex, b)
      in 0 end
    else if mode = M_STRING_ESC then
      if b = 0x22 then let
        val () = append_hex_byte(p, hex, 0x22)
        val () = ref_set_elt(p.mode, M_STRING)
      in 0 end
      else if b = 0x5C then let
        val () = append_hex_byte(p, hex, 0x5C)
        val () = ref_set_elt(p.mode, M_STRING)
      in 0 end
      else if b = 0x2F then let
        val () = append_hex_byte(p, hex, 0x2F)
        val () = ref_set_elt(p.mode, M_STRING)
      in 0 end
      else if b = 0x62 then let
        val () = append_hex_byte(p, hex, 0x08)
        val () = ref_set_elt(p.mode, M_STRING)
      in 0 end
      else if b = 0x66 then let
        val () = append_hex_byte(p, hex, 0x0C)
        val () = ref_set_elt(p.mode, M_STRING)
      in 0 end
      else if b = 0x6E then let
        val () = append_hex_byte(p, hex, 0x0A)
        val () = ref_set_elt(p.mode, M_STRING)
      in 0 end
      else if b = 0x72 then let
        val () = append_hex_byte(p, hex, 0x0D)
        val () = ref_set_elt(p.mode, M_STRING)
      in 0 end
      else if b = 0x74 then let
        val () = append_hex_byte(p, hex, 0x09)
        val () = ref_set_elt(p.mode, M_STRING)
      in 0 end
      else if b = 0x75 then let
        val () = ref_set_elt(p.mode, M_STRING_U)
        val () = ref_set_elt(p.hex_count, 0)
        val () = ref_set_elt(p.hex_val, 0)
      in 0 end
      else let
        val () = set_fail(p, E_ESCAPE, at)
      in 1 end
    else if mode = M_STRING_U then let
      val d = hex_value(b)
    in
      if d < 0 then let
        val () = set_fail(p, E_UNICODE, at)
      in 1 end
      else let
        val count = ref_get_elt(p.hex_count) + 1
        val value = ref_get_elt(p.hex_val) * 16 + d
        val () = ref_set_elt(p.hex_count, count)
        val () = ref_set_elt(p.hex_val, value)
      in
        if count < 4 then 0
        else if value >= 0xD800 && value <= 0xDBFF then let
          val () = ref_set_elt(p.surr_high, value)
          val () = ref_set_elt(p.hex_count, 0)
          val () = ref_set_elt(p.hex_val, 0)
          val () = ref_set_elt(p.mode, M_STRING_SURR_BS)
        in 0 end
        else if value >= 0xDC00 && value <= 0xDFFF then let
          val () = set_fail(p, E_SURROGATE, at)
        in 1 end
        else let
          val () = append_utf8_cp(p, hex, value)
          val () = ref_set_elt(p.mode, M_STRING)
        in 0 end
      end
    end
    else if mode = M_STRING_SURR_BS then
      if b = 0x5C then let
        val () = ref_set_elt(p.mode, M_STRING_SURR_U)
      in 0 end
      else let
        val () = set_fail(p, E_SURROGATE, at)
      in 1 end
    else if mode = M_STRING_SURR_U then
      if b = 0x75 then let
        val () = ref_set_elt(p.mode, M_STRING_SURR_HEX)
        val () = ref_set_elt(p.hex_count, 0)
        val () = ref_set_elt(p.hex_val, 0)
      in 0 end
      else let
        val () = set_fail(p, E_SURROGATE, at)
      in 1 end
    else if mode = M_STRING_SURR_HEX then let
      val d = hex_value(b)
    in
      if d < 0 then let
        val () = set_fail(p, E_UNICODE, at)
      in 1 end
      else let
        val count = ref_get_elt(p.hex_count) + 1
        val value = ref_get_elt(p.hex_val) * 16 + d
        val () = ref_set_elt(p.hex_count, count)
        val () = ref_set_elt(p.hex_val, value)
      in
        if count < 4 then 0
        else if value < 0xDC00 || value > 0xDFFF then let
          val () = set_fail(p, E_SURROGATE, at)
        in 1 end
        else let
          val high = ref_get_elt(p.surr_high)
          val cp = 0x10000 + (high - 0xD800) * 1024 + (value - 0xDC00)
          val () = append_utf8_cp(p, hex, cp)
          val () = ref_set_elt(p.mode, M_STRING)
        in 0 end
      end
    end
    else if mode = M_NUMBER then let
      val ns = ref_get_elt(p.num_state)
    in
      if ns = N_MINUS then
        if b = 0x30 then let
          val () = put_byte(num, b)
          val () = ref_set_elt(p.num_state, N_ZERO)
        in 0 end
        else if b >= 0x31 && b <= 0x39 then let
          val () = put_byte(num, b)
          val () = ref_set_elt(p.num_state, N_INT)
        in 0 end
        else let
          val () = set_fail(p, E_NUMBER, at)
        in 1 end
      else if ns = N_ZERO then
        if b = 0x2E then let
          val () = put_byte(num, b)
          val () = ref_set_elt(p.num_state, N_DOT)
        in 0 end
        else if b = 0x65 || b = 0x45 then let
          val () = put_byte(num, b)
          val () = ref_set_elt(p.num_state, N_EXP)
        in 0 end
        else if b >= 0x30 && b <= 0x39 then let
          val () = set_fail(p, E_NUMBER, at)
        in 1 end
        else let
          val () = flush_number(p, out, num)
          val () = complete_value(p)
        in 2 end
      else if ns = N_INT then
        if b >= 0x30 && b <= 0x39 then let
          val () = put_byte(num, b)
        in 0 end
        else if b = 0x2E then let
          val () = put_byte(num, b)
          val () = ref_set_elt(p.num_state, N_DOT)
        in 0 end
        else if b = 0x65 || b = 0x45 then let
          val () = put_byte(num, b)
          val () = ref_set_elt(p.num_state, N_EXP)
        in 0 end
        else let
          val () = flush_number(p, out, num)
          val () = complete_value(p)
        in 2 end
      else if ns = N_DOT then
        if b >= 0x30 && b <= 0x39 then let
          val () = put_byte(num, b)
          val () = ref_set_elt(p.num_state, N_FRAC)
        in 0 end
        else let
          val () = set_fail(p, E_NUMBER, at)
        in 1 end
      else if ns = N_FRAC then
        if b >= 0x30 && b <= 0x39 then let
          val () = put_byte(num, b)
        in 0 end
        else if b = 0x65 || b = 0x45 then let
          val () = put_byte(num, b)
          val () = ref_set_elt(p.num_state, N_EXP)
        in 0 end
        else let
          val () = flush_number(p, out, num)
          val () = complete_value(p)
        in 2 end
      else if ns = N_EXP then
        if b = 0x2B || b = 0x2D then let
          val () = put_byte(num, b)
          val () = ref_set_elt(p.num_state, N_EXP_SIGN)
        in 0 end
        else if b >= 0x30 && b <= 0x39 then let
          val () = put_byte(num, b)
          val () = ref_set_elt(p.num_state, N_EXP_DIGITS)
        in 0 end
        else let
          val () = set_fail(p, E_NUMBER, at)
        in 1 end
      else if ns = N_EXP_SIGN then
        if b >= 0x30 && b <= 0x39 then let
          val () = put_byte(num, b)
          val () = ref_set_elt(p.num_state, N_EXP_DIGITS)
        in 0 end
        else let
          val () = set_fail(p, E_NUMBER, at)
        in 1 end
      else if ns = N_EXP_DIGITS then
        if b >= 0x30 && b <= 0x39 then let
          val () = put_byte(num, b)
        in 0 end
        else let
          val () = flush_number(p, out, num)
          val () = complete_value(p)
        in 2 end
      else let
        val () = set_fail(p, E_NUMBER, at)
      in 1 end
    end
    else if mode = M_LITERAL then let
      val kind = ref_get_elt(p.lit_kind)
      val idx = ref_get_elt(p.lit_idx)
      val expected = lit_char(kind, idx)
    in
      if b <> expected then let
        val () = set_fail(p, E_LITERAL, at)
      in 1 end
      else let
        val idx2 = idx + 1
        val () = ref_set_elt(p.lit_idx, idx2)
      in
        if idx2 = lit_len(kind) then let
          val () =
            if kind = L_TRUE then
              (let val _ = $SBF.stringbuf_insert_string(out, "t") in () end)
            else if kind = L_FALSE then
              (let val _ = $SBF.stringbuf_insert_string(out, "f") in () end)
            else
              (let val _ = $SBF.stringbuf_insert_string(out, "n") in () end)
          val () = complete_value(p)
        in 0 end
        else 0
      end
    end
    else if mode = M_ROOT_START then
      if is_ws(b) then 0
      else start_value(p, b, out, num, hex, at)
    else if mode = M_ROOT_DONE then
      if is_ws(b) then 0
      else if b >= 0x80 then start_utf8_out(p, b, E_TRAILING, at)
      else let
        val () = set_fail(p, E_TRAILING, at)
      in 1 end
    else if mode = M_ARRAY_FIRST then
      if is_ws(b) then 0
      else if b = 0x5D then close_container(p, 1, at, out)
      else start_value(p, b, out, num, hex, at)
    else if mode = M_ARRAY_VALUE then
      if is_ws(b) then 0
      else if b = 0x5D then let
        val () = set_fail(p, E_EXPECTED, at)
      in 1 end
      else start_value(p, b, out, num, hex, at)
    else if mode = M_ARRAY_AFTER then
      if is_ws(b) then 0
      else if b = 0x2C then let
        val () = ref_set_elt(p.mode, M_ARRAY_VALUE)
      in 0 end
      else if b = 0x5D then close_container(p, 1, at, out)
      else if b >= 0x80 then start_utf8_out(p, b, E_EXPECTED, at)
      else let
        val () = set_fail(p, E_EXPECTED, at)
      in 1 end
    else if mode = M_OBJECT_FIRST then
      if is_ws(b) then 0
      else if b = 0x7D then close_container(p, 2, at, out)
      else if b = 0x22 then let
        val () = start_string(p, 1, hex)
      in 0 end
      else if b >= 0x80 then start_utf8_out(p, b, E_EXPECTED, at)
      else let
        val () = set_fail(p, E_EXPECTED, at)
      in 1 end
    else if mode = M_OBJECT_KEY then
      if is_ws(b) then 0
      else if b = 0x7D then let
        val () = set_fail(p, E_EXPECTED, at)
      in 1 end
      else if b = 0x22 then let
        val () = start_string(p, 1, hex)
      in 0 end
      else if b >= 0x80 then start_utf8_out(p, b, E_EXPECTED, at)
      else let
        val () = set_fail(p, E_EXPECTED, at)
      in 1 end
    else if mode = M_OBJECT_COLON then
      if is_ws(b) then 0
      else if b = 0x3A then let
        val () = ref_set_elt(p.mode, M_OBJECT_VALUE)
      in 0 end
      else if b >= 0x80 then start_utf8_out(p, b, E_EXPECTED, at)
      else let
        val () = set_fail(p, E_EXPECTED, at)
      in 1 end
    else if mode = M_OBJECT_VALUE then
      if is_ws(b) then 0
      else start_value(p, b, out, num, hex, at)
    else if mode = M_OBJECT_AFTER then
      if is_ws(b) then 0
      else if b = 0x2C then let
        val () = ref_set_elt(p.mode, M_OBJECT_KEY)
      in 0 end
      else if b = 0x7D then close_container(p, 2, at, out)
      else if b >= 0x80 then start_utf8_out(p, b, E_EXPECTED, at)
      else let
        val () = set_fail(p, E_EXPECTED, at)
      in 1 end
    else let
      val () = set_fail(p, E_EXPECTED, at)
    in 1 end
  end
end

fun feed_byte(p: pstate, b: int, out: !$SBF.stringbuf,
              num: !$SBF.stringbuf, hex: !$SBF.stringbuf): int = let
  val cur_fail = ref_get_elt(p.fail)
in
  if cur_fail <> 0 then ~1
  else let
    val at = ref_get_elt(p.pos)
    val r = dispatch_byte(p, b, out, num, hex, at)
  in
    if r = 2 then feed_byte(p, b, out, num, hex)
    else if r = 0 then let
      val () = ref_set_elt(p.pos, at + 1)
    in 0 end
    else ~1
  end
end

fun feed_range(p: pstate, buf: !$SBF.stringbuf,
               start: int, stop: int, out: !$SBF.stringbuf,
               num: !$SBF.stringbuf, hex: !$SBF.stringbuf): int = let
  var i: int = start
  and failed: int = 0
  val () = for (i := start; i < stop && failed = 0; i := i + 1) {
    val b = $SBF.stringbuf_get_at(buf, g0int2uint_int_size(i))
    val r = feed_byte(p, b, out, num, hex)
    val () = failed := r
  }
in failed end

fun write_error_message(code: int, err: !$SBF.stringbuf): void =
  if code = E_UTF8 then
    (let val _ = $SBF.stringbuf_insert_string(err, "invalid UTF-8") in () end)
  else if code = E_STRING_CTRL then
    (let val _ = $SBF.stringbuf_insert_string(err, "unescaped control character in string") in () end)
  else if code = E_ESCAPE then
    (let val _ = $SBF.stringbuf_insert_string(err, "invalid string escape") in () end)
  else if code = E_UNICODE then
    (let val _ = $SBF.stringbuf_insert_string(err, "invalid Unicode escape") in () end)
  else if code = E_SURROGATE then
    (let val _ = $SBF.stringbuf_insert_string(err, "invalid UTF-16 surrogate pair") in () end)
  else if code = E_NUMBER then
    (let val _ = $SBF.stringbuf_insert_string(err, "invalid number") in () end)
  else if code = E_TRAILING then
    (let val _ = $SBF.stringbuf_insert_string(err, "trailing data after JSON value") in () end)
  else if code = E_EXPECTED then
    (let val _ = $SBF.stringbuf_insert_string(err, "unexpected character or missing token") in () end)
  else if code = E_DEPTH then
    (let val _ = $SBF.stringbuf_insert_string(err, "maximum nesting depth exceeded") in () end)
  else if code = E_EOF then
    (let val _ = $SBF.stringbuf_insert_string(err, "unexpected end of input") in () end)
  else if code = E_LITERAL then
    (let val _ = $SBF.stringbuf_insert_string(err, "invalid literal") in () end)
  else
    (let val _ = $SBF.stringbuf_insert_string(err, "invalid JSON") in () end)

fun write_error(p: pstate, err: !$SBF.stringbuf): void = let
  val code = ref_get_elt(p.fail)
  val at = ref_get_elt(p.fail_pos)
  val () = $SBF.stringbuf_remove_all(err)
  val _ = $SBF.stringbuf_insert_string(err, "JSON parse error at byte ")
  val _ = $SBF.stringbuf_insert_int(err, at)
  val _ = $SBF.stringbuf_insert_string(err, ": ")
  val () = write_error_message(code, err)
in () end

fun number_is_complete(ns: int): bool =
  ns = N_ZERO || ns = N_INT || ns = N_FRAC || ns = N_EXP_DIGITS

fun finish_parse(p: pstate, outbuf: !$SBF.stringbuf,
                 numbuf: !$SBF.stringbuf, hexbuf: !$SBF.stringbuf,
                 out: !$SBF.stringbuf, err: !$SBF.stringbuf): int = let
  val cur_fail = ref_get_elt(p.fail)
in
  if cur_fail <> 0 then let
    val () = write_error(p, err)
  in 1 end
  else let
    val u8need = ref_get_elt(p.u8_need)
    val mode = ref_get_elt(p.mode)
    val at = ref_get_elt(p.pos)
  in
    if u8need > 0 then let
      val () = set_fail(p, E_UTF8, at)
      val () = write_error(p, err)
    in 1 end
    else if mode = M_NUMBER then let
      val ns = ref_get_elt(p.num_state)
    in
      if number_is_complete(ns) then let
        val () = flush_number(p, outbuf, numbuf)
        val () = complete_value(p)
        val mode2 = ref_get_elt(p.mode)
      in
        if mode2 = M_ROOT_DONE then let
          val () = append_sbuf(out, outbuf)
        in 0 end
        else let
          val () = set_fail(p, E_EOF, at)
          val () = write_error(p, err)
        in 1 end
      end
      else let
        val () = set_fail(p, E_NUMBER, at)
        val () = write_error(p, err)
      in 1 end
    end
    else if mode = M_LITERAL then let
      val () = set_fail(p, E_LITERAL, at)
      val () = write_error(p, err)
    in 1 end
    else if mode = M_ROOT_DONE then let
      val () = append_sbuf(out, outbuf)
    in 0 end
    else if mode = M_ROOT_START then let
      val () = set_fail(p, E_EOF, at)
      val () = write_error(p, err)
    in 1 end
    else if mode = M_STRING_SURR_BS || mode = M_STRING_SURR_U
         || mode = M_STRING_SURR_HEX then let
      val () = set_fail(p, E_SURROGATE, at)
      val () = write_error(p, err)
    in 1 end
    else let
      val () = set_fail(p, E_EOF, at)
      val () = write_error(p, err)
    in 1 end
  end
end

fun range_valid(total: int, start: int, len: int): bool =
  start >= 0 && len >= 0 && start <= total && len <= total - start

fun write_range_error(err: !$SBF.stringbuf): void = let
  val () = $SBF.stringbuf_remove_all(err)
  val _ = $SBF.stringbuf_insert_string(err,
    "JSON parse error: byte range out of bounds")
in () end

implement json_parse_bytes_chunked
  (buf, start, len, chunk, out, err) = let
  val total = sz2i($SBF.stringbuf_get_size(buf))
in
  if ~(range_valid(total, start, len)) then let
    val () = write_range_error(err)
  in 1 end
  else let
    val p = pnew()
    val outbuf = $SBF.stringbuf_make_nil(64)
    val numbuf = $SBF.stringbuf_make_nil(32)
    val hexbuf = $SBF.stringbuf_make_nil(32)
    val csize: int = (if chunk <= 0 then 1 else chunk): int
    val stop: int = start + len
    var i: int = start
    and failed: int = 0
    val () = $SBF.stringbuf_remove_all(err)
    val () = for (i := start; i < stop && failed = 0; i := i + csize) {
      val lim: int = (if i + csize < stop then i + csize else stop): int
      val r = feed_range(p, buf, i, lim, outbuf, numbuf, hexbuf)
      val () = failed := r
    }
    val rc: int =
      (if failed <> 0 then let
        val () = write_error(p, err)
      in 1 end
      else finish_parse(p, outbuf, numbuf, hexbuf, out, err)): int
    val () = $SBF.stringbuf_free(outbuf)
    val () = $SBF.stringbuf_free(numbuf)
    val () = $SBF.stringbuf_free(hexbuf)
  in rc end
end

implement json_parse_bytes
  (buf, start, len, out, err) =
  json_parse_bytes_chunked(buf, start, len, 1, out, err)

implement json_parse_bytes_split
  (buf, start, len, split, out, err) = let
  val total = sz2i($SBF.stringbuf_get_size(buf))
in
  if ~(range_valid(total, start, len)) || split < 0 || split > len then let
    val () = write_range_error(err)
  in 1 end
  else let
    val p = pnew()
    val outbuf = $SBF.stringbuf_make_nil(64)
    val numbuf = $SBF.stringbuf_make_nil(32)
    val hexbuf = $SBF.stringbuf_make_nil(32)
    val mid = start + split
    val stop: int = start + len
    val () = $SBF.stringbuf_remove_all(err)
    val r1: int = feed_range(p, buf, start, mid, outbuf, numbuf, hexbuf)
    val r2: int =
      (if r1 <> 0 then r1
      else feed_range(p, buf, mid, stop, outbuf, numbuf, hexbuf)): int
    val rc: int =
      (if r2 <> 0 then let
        val () = write_error(p, err)
      in 1 end
      else finish_parse(p, outbuf, numbuf, hexbuf, out, err)): int
    val () = $SBF.stringbuf_free(outbuf)
    val () = $SBF.stringbuf_free(numbuf)
    val () = $SBF.stringbuf_free(hexbuf)
  in rc end
end

fun read_fileref_loop(inp: FILEref, p: pstate,
                      out: !$SBF.stringbuf, num: !$SBF.stringbuf,
                      hex: !$SBF.stringbuf): int = let
  val b = fileref_getc(inp)
in
  if b < 0 then 0
  else let
    val r = feed_byte(p, b, out, num, hex)
  in
    if r <> 0 then r
    else read_fileref_loop(inp, p, out, num, hex)
  end
end

implement json_parse_fileref
  (inp, out, err) = let
  val p = pnew()
  val outbuf = $SBF.stringbuf_make_nil(64)
  val numbuf = $SBF.stringbuf_make_nil(32)
  val hexbuf = $SBF.stringbuf_make_nil(32)
  val () = $SBF.stringbuf_remove_all(err)
  val r = read_fileref_loop(inp, p, outbuf, numbuf, hexbuf)
  val rc =
    if r <> 0 then let
      val () = write_error(p, err)
    in 1 end
    else finish_parse(p, outbuf, numbuf, hexbuf, out, err)
  val () = $SBF.stringbuf_free(outbuf)
  val () = $SBF.stringbuf_free(numbuf)
  val () = $SBF.stringbuf_free(hexbuf)
in rc end

implement json_hex_string(text) = let
  val tmp = $SBF.stringbuf_make_nil(64)
  val _ = $SBF.stringbuf_insert_string(tmp, text)
  val n = sz2i($SBF.stringbuf_get_size(tmp))
  val out = $SBF.stringbuf_make_nil(64)
  var i: int = 0
  val () = for (i := 0; i < n; i := i + 1) {
    val b = $SBF.stringbuf_get_at(tmp, g0int2uint_int_size(i))
    val () = append_hex_byte_plain(out, b)
  }
  val () = $SBF.stringbuf_free(tmp)
  val res = sbuf_to_string(out)
  val () = $SBF.stringbuf_free(out)
in res end

implement json_hex_buf(buf, start, len) = let
  val total = sz2i($SBF.stringbuf_get_size(buf))
  val st: int = (if start < 0 then 0 else if start > total then total else start): int
  val rem: int = total - st
  val ln: int = (if len < 0 then 0 else if len > rem then rem else len): int
  val out = $SBF.stringbuf_make_nil(64)
  var i: int = st
  val () = for (i := st; i < st + ln; i := i + 1) {
    val b = $SBF.stringbuf_get_at(buf, g0int2uint_int_size(i))
    val () = append_hex_byte_plain(out, b)
  }
  val res = sbuf_to_string(out)
  val () = $SBF.stringbuf_free(out)
in res end
