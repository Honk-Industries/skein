#define ATS_DYNLOADFLAG 0
#include "share/atspre_staload.hats"
staload SBF = "libats/SATS/stringbuf.sats"
staload _ = "libats/DATS/stringbuf.dats"
staload "./sha256.sats"

fn ulit(x: int): ulint = g0int2uint_int_ulint(x)
fn uint_of(x: ulint): int = g0uint2int_uint_int(g0uint2uint_ulint_uint(x))

fn uand(a: ulint, b: ulint): ulint = g0uint_land_ulint(a, b)
fn uor(a: ulint, b: ulint): ulint = g0uint_lor_ulint(a, b)
fn uxor(a: ulint, b: ulint): ulint = g0uint_lxor_ulint(a, b)
fn unot(a: ulint): ulint = g0uint_lnot_ulint(a)
fn uadd(a: ulint, b: ulint): ulint = g0uint_add_ulint(a, b)
fn umul(a: ulint, b: ulint): ulint = g0uint_mul_ulint(a, b)

typedef ShaState = @{
  h0 = ulint, h1 = ulint, h2 = ulint, h3 = ulint,
  h4 = ulint, h5 = ulint, h6 = ulint, h7 = ulint
}

fn sha_mask(x: ulint): ulint =
  let val m = g0uint_sub_ulint(g0uint_lsl_ulint(ulit(1), 32), ulit(1)) in
    uand(x, m)
  end

fun sha_lsr_dyn(x: ulint, n: int): ulint =
  if n <= 0 then x
  else if n >= 64 then ulit(0)
  else sha_lsr_dyn(g0uint_lsr_ulint(x, 1), n - 1)

fun sha_lsl_dyn(x: ulint, n: int): ulint =
  if n <= 0 then x
  else if n >= 64 then ulit(0)
  else sha_lsl_dyn(g0uint_lsl_ulint(x, 1), n - 1)

fn sha_rotr(x: ulint, n: int): ulint = let
  val m = sha_mask(x)
in
  sha_mask(uor(sha_lsr_dyn(m, n), sha_lsl_dyn(m, 32 - n)))
end

fun list_nth_ulint(xs: List0(ulint), k: int): ulint =
  case xs of
  | list_nil () => ulit(0)
  | list_cons(x, rest) =>
      if k = 0 then x else list_nth_ulint(rest, k - 1)

fun list_snoc_ulint(xs: List0(ulint), x: ulint): List0(ulint) =
  case xs of
  | list_nil () => list_cons(x, list_nil ())
  | list_cons(y, rest) => list_cons(y, list_snoc_ulint(rest, x))

fn sha_schedule_next(ws: List0(ulint), i: int): ulint = let
  val w16 = list_nth_ulint(ws, i - 16)
  val w15 = list_nth_ulint(ws, i - 15)
  val w7 = list_nth_ulint(ws, i - 7)
  val w2 = list_nth_ulint(ws, i - 2)
  val s0 = uxor(uxor(sha_rotr(w15, 7), sha_rotr(w15, 18)),
                g0uint_lsr_ulint(sha_mask(w15), 3))
  val s1 = uxor(uxor(sha_rotr(w2, 17), sha_rotr(w2, 19)),
                g0uint_lsr_ulint(sha_mask(w2), 10))
in
  sha_mask(uadd(uadd(w16, s0), uadd(w7, s1)))
end

fun sha_schedule(ws: List0(ulint), i: int): List0(ulint) =
  if i >= 64 then ws
  else let
    val nxt = sha_schedule_next(ws, i)
  in
    sha_schedule(list_snoc_ulint(ws, nxt), i + 1)
  end

fn sha_k(i: int): ulint =
  if i < 16 then
    (if i < 4 then
       (if i < 2 then (if i = 0 then ulit(0x428a2f98) else ulit(0x71374491))
        else (if i = 2 then ulit(0xb5c0fbcf) else ulit(0xe9b5dba5)))
     else if i < 8 then
       (if i < 6 then (if i = 4 then ulit(0x3956c25b) else ulit(0x59f111f1))
        else (if i = 6 then ulit(0x923f82a4) else ulit(0xab1c5ed5)))
     else if i < 12 then
       (if i < 10 then (if i = 8 then ulit(0xd807aa98) else ulit(0x12835b01))
        else (if i = 10 then ulit(0x243185be) else ulit(0x550c7dc3)))
     else
       (if i < 14 then (if i = 12 then ulit(0x72be5d74) else ulit(0x80deb1fe))
        else (if i = 14 then ulit(0x9bdc06a7) else ulit(0xc19bf174))))
  else if i < 32 then
    (if i < 20 then
       (if i < 18 then (if i = 16 then ulit(0xe49b69c1) else ulit(0xefbe4786))
        else (if i = 18 then ulit(0x0fc19dc6) else ulit(0x240ca1cc)))
     else if i < 24 then
       (if i < 22 then (if i = 20 then ulit(0x2de92c6f) else ulit(0x4a7484aa))
        else (if i = 22 then ulit(0x5cb0a9dc) else ulit(0x76f988da)))
     else if i < 28 then
       (if i < 26 then (if i = 24 then ulit(0x983e5152) else ulit(0xa831c66d))
        else (if i = 26 then ulit(0xb00327c8) else ulit(0xbf597fc7)))
     else
       (if i < 30 then (if i = 28 then ulit(0xc6e00bf3) else ulit(0xd5a79147))
        else (if i = 30 then ulit(0x06ca6351) else ulit(0x14292967))))
  else if i < 48 then
    (if i < 36 then
       (if i < 34 then (if i = 32 then ulit(0x27b70a85) else ulit(0x2e1b2138))
        else (if i = 34 then ulit(0x4d2c6dfc) else ulit(0x53380d13)))
     else if i < 40 then
       (if i < 38 then (if i = 36 then ulit(0x650a7354) else ulit(0x766a0abb))
        else (if i = 38 then ulit(0x81c2c92e) else ulit(0x92722c85)))
     else if i < 44 then
       (if i < 42 then (if i = 40 then ulit(0xa2bfe8a1) else ulit(0xa81a664b))
        else (if i = 42 then ulit(0xc24b8b70) else ulit(0xc76c51a3)))
     else
       (if i < 46 then (if i = 44 then ulit(0xd192e819) else ulit(0xd6990624))
        else (if i = 46 then ulit(0xf40e3585) else ulit(0x106aa070))))
  else
    (if i < 56 then
       (if i < 52 then
          (if i < 50 then (if i = 48 then ulit(0x19a4c116) else ulit(0x1e376c08))
           else (if i = 50 then ulit(0x2748774c) else ulit(0x34b0bcb5)))
        else
          (if i < 54 then (if i = 52 then ulit(0x391c0cb3) else ulit(0x4ed8aa4a))
           else (if i = 54 then ulit(0x5b9cca4f) else ulit(0x682e6ff3))))
     else if i < 60 then
       (if i < 58 then (if i = 56 then ulit(0x748f82ee) else ulit(0x78a5636f))
        else (if i = 58 then ulit(0x84c87814) else ulit(0x8cc70208)))
     else
       (if i < 62 then (if i = 60 then ulit(0x90befffa) else ulit(0xa4506ceb))
        else (if i = 62 then ulit(0xbef9a3f7) else ulit(0xc67178f2))))

fun sha_rounds(work: ShaState, ws: List0(ulint), i: int): ShaState =
  case ws of
  | list_nil () => work
  | list_cons(w, rest) => let
      val a = work.h0
      val b = work.h1
      val c = work.h2
      val d = work.h3
      val e = work.h4
      val f = work.h5
      val g = work.h6
      val h = work.h7
      val S1 = uxor(uxor(sha_rotr(e, 6), sha_rotr(e, 11)), sha_rotr(e, 25))
      val ch = uxor(uand(e, f), uand(unot(e), g))
      val t1 = sha_mask(uadd(uadd(uadd(h, S1), uadd(ch, sha_k(i))), w))
      val S0 = uxor(uxor(sha_rotr(a, 2), sha_rotr(a, 13)), sha_rotr(a, 22))
      val maj = uxor(uxor(uand(a, b), uand(a, c)), uand(b, c))
      val t2 = sha_mask(uadd(S0, maj))
      val nxt = @{
        h0 = sha_mask(uadd(t1, t2)), h1 = a, h2 = b, h3 = c,
        h4 = sha_mask(uadd(d, t1)), h5 = e, h6 = f, h7 = g
      }
    in
      sha_rounds(nxt, rest, i + 1)
    end

fn sha_compress(st: ShaState, ws0: List0(ulint)): ShaState = let
  val ws = sha_schedule(ws0, 16)
  val w = sha_rounds(st, ws, 0)
in
  @{
    h0 = sha_mask(uadd(st.h0, w.h0)), h1 = sha_mask(uadd(st.h1, w.h1)),
    h2 = sha_mask(uadd(st.h2, w.h2)), h3 = sha_mask(uadd(st.h3, w.h3)),
    h4 = sha_mask(uadd(st.h4, w.h4)), h5 = sha_mask(uadd(st.h5, w.h5)),
    h6 = sha_mask(uadd(st.h6, w.h6)), h7 = sha_mask(uadd(st.h7, w.h7))
  }
end

fn vbyte
  (abuf: !$SBF.stringbuf, alen: int,
   bbuf: !$SBF.stringbuf, bstart: int, blen: int, idx: int): int =
  if idx < 0 then 0
  else if idx < alen then
    let val v = $SBF.stringbuf_get_at(abuf, g1ofg0_uint(g0int2uint_int_size(idx))) in
      if v < 0 then 0 else v
    end
  else let
    val j = g0int_sub_int(idx, alen)
  in
    if j >= blen then 0
    else let
      val k = g0int_add_int(bstart, j)
      val v = $SBF.stringbuf_get_at(bbuf, g1ofg0_uint(g0int2uint_int_size(k)))
    in
      if v < 0 then 0 else v
    end
  end

fn sha_word_from_block
  (abuf: !$SBF.stringbuf, alen: int,
   bbuf: !$SBF.stringbuf, bstart: int, blen: int, base: int, j: int): ulint = let
  val i = g0int_add_int(base, g0int_mul_int(j, 4))
  val b0 = ulit(vbyte(abuf, alen, bbuf, bstart, blen, i))
  val b1 = ulit(vbyte(abuf, alen, bbuf, bstart, blen, g0int_add_int(i, 1)))
  val b2 = ulit(vbyte(abuf, alen, bbuf, bstart, blen, g0int_add_int(i, 2)))
  val b3 = ulit(vbyte(abuf, alen, bbuf, bstart, blen, g0int_add_int(i, 3)))
in
  sha_mask(uor(uor(g0uint_lsl_ulint(b0, 24), g0uint_lsl_ulint(b1, 16)),
               uor(g0uint_lsl_ulint(b2, 8), b3)))
end

fun sha_block_words
  (abuf: !$SBF.stringbuf, alen: int,
   bbuf: !$SBF.stringbuf, bstart: int, blen: int, base: int, j: int): List0(ulint) =
  if j >= 16 then list_nil ()
  else list_cons(
    sha_word_from_block(abuf, alen, bbuf, bstart, blen, base, j),
    sha_block_words(abuf, alen, bbuf, bstart, blen, base, g0int_add_int(j, 1)))

fun sha_process_blocks
  (st: ShaState,
   abuf: !$SBF.stringbuf, alen: int,
   bbuf: !$SBF.stringbuf, bstart: int, blen: int,
   off: int, nblocks: int): ShaState =
  if nblocks <= 0 then st
  else let
    val ws = sha_block_words(abuf, alen, bbuf, bstart, blen, off, 0)
    val st2 = sha_compress(st, ws)
  in
    sha_process_blocks(st2, abuf, alen, bbuf, bstart, blen,
                       g0int_add_int(off, 64), nblocks - 1)
  end

fn sha_pad_byte
  (abuf: !$SBF.stringbuf, alen: int,
   bbuf: !$SBF.stringbuf, bstart: int, blen: int,
   vstart: int, rem: int,
   block_start: int, block_len: int, total_len: ulint, pos: int): int =
  if pos < rem then vbyte(abuf, alen, bbuf, bstart, blen, g0int_add_int(vstart, pos))
  else if pos = rem then 0x80
  else if pos >= block_len - 8 then let
    val k = pos - (block_len - 8)
    val bits = umul(total_len, ulit(8))
    val shift = g0int_mul_int(g0int_sub_int(7, k), 8)
  in
    uint_of(uand(sha_lsr_dyn(bits, shift), ulit(0xff)))
  end
  else 0

fn sha_pad_word
  (abuf: !$SBF.stringbuf, alen: int,
   bbuf: !$SBF.stringbuf, bstart: int, blen: int,
   vstart: int, rem: int,
   block_start: int, block_len: int, total_len: ulint, j: int): ulint = let
  val base = g0int_add_int(block_start, g0int_mul_int(j, 4))
  val b0 = ulit(sha_pad_byte(abuf, alen, bbuf, bstart, blen, vstart, rem,
                             block_start, block_len, total_len, base))
  val b1 = ulit(sha_pad_byte(abuf, alen, bbuf, bstart, blen, vstart, rem,
                             block_start, block_len, total_len, g0int_add_int(base, 1)))
  val b2 = ulit(sha_pad_byte(abuf, alen, bbuf, bstart, blen, vstart, rem,
                             block_start, block_len, total_len, g0int_add_int(base, 2)))
  val b3 = ulit(sha_pad_byte(abuf, alen, bbuf, bstart, blen, vstart, rem,
                             block_start, block_len, total_len, g0int_add_int(base, 3)))
in
  sha_mask(uor(uor(g0uint_lsl_ulint(b0, 24), g0uint_lsl_ulint(b1, 16)),
               uor(g0uint_lsl_ulint(b2, 8), b3)))
end

fun sha_pad_words
  (abuf: !$SBF.stringbuf, alen: int,
   bbuf: !$SBF.stringbuf, bstart: int, blen: int,
   vstart: int, rem: int,
   block_start: int, block_len: int, total_len: ulint, j: int): List0(ulint) =
  if j >= 16 then list_nil ()
  else list_cons(
    sha_pad_word(abuf, alen, bbuf, bstart, blen, vstart, rem,
                 block_start, block_len, total_len, j),
    sha_pad_words(abuf, alen, bbuf, bstart, blen, vstart, rem,
                  block_start, block_len, total_len, g0int_add_int(j, 1)))

fn sha_hex_nibble(n: int): charNZ =
  checkast_charNZ(int2char0(if n < 10 then 48 + n else 87 + n), "hex digit")

fn sha_emit_word(sbf: !$SBF.stringbuf, w: ulint): void = let
  val x = sha_mask(w)
in
  let val _ = $SBF.stringbuf_insert_char(sbf, sha_hex_nibble(uint_of(g0uint_lsr_ulint(x, 28)))) in
  let val _ = $SBF.stringbuf_insert_char(sbf, sha_hex_nibble(uint_of(uand(g0uint_lsr_ulint(x, 24), ulit(15))))) in
  let val _ = $SBF.stringbuf_insert_char(sbf, sha_hex_nibble(uint_of(uand(g0uint_lsr_ulint(x, 20), ulit(15))))) in
  let val _ = $SBF.stringbuf_insert_char(sbf, sha_hex_nibble(uint_of(uand(g0uint_lsr_ulint(x, 16), ulit(15))))) in
  let val _ = $SBF.stringbuf_insert_char(sbf, sha_hex_nibble(uint_of(uand(g0uint_lsr_ulint(x, 12), ulit(15))))) in
  let val _ = $SBF.stringbuf_insert_char(sbf, sha_hex_nibble(uint_of(uand(g0uint_lsr_ulint(x, 8), ulit(15))))) in
  let val _ = $SBF.stringbuf_insert_char(sbf, sha_hex_nibble(uint_of(uand(g0uint_lsr_ulint(x, 4), ulit(15))))) in
  let val _ = $SBF.stringbuf_insert_char(sbf, sha_hex_nibble(uint_of(uand(x, ulit(15))))) in
    ()
  end end end end end end end end
end

fn sha_state_hex(st: ShaState): string = let
  val out = $SBF.stringbuf_make_nil(64)
  val () = sha_emit_word(out, st.h0)
  val () = sha_emit_word(out, st.h1)
  val () = sha_emit_word(out, st.h2)
  val () = sha_emit_word(out, st.h3)
  val () = sha_emit_word(out, st.h4)
  val () = sha_emit_word(out, st.h5)
  val () = sha_emit_word(out, st.h6)
  val () = sha_emit_word(out, st.h7)
  val sp = $SBF.stringbuf_takeout_all(out)
  val () = $SBF.stringbuf_free(out)
  val s = strptr2string(sp)
in
  g0ofg1_string(s)
end

implement sha256_hex_pair
  (abuf, alen, bbuf, bstart, blen) = let
  val alen0 = if alen < 0 then 0 else alen
  val blen0 = if blen < 0 then 0 else blen
  val total = g0int_add_int(alen0, blen0)
  val nblocks = g0int_div_int(total, 64)
  val rem = g0int_sub_int(total, g0int_mul_int(nblocks, 64))
  val init = @{
    h0 = ulit(0x6a09e667), h1 = ulit(0xbb67ae85),
    h2 = ulit(0x3c6ef372), h3 = ulit(0xa54ff53a),
    h4 = ulit(0x510e527f), h5 = ulit(0x9b05688c),
    h6 = ulit(0x1f83d9ab), h7 = ulit(0x5be0cd19)
  }
  val st1 = sha_process_blocks(init, abuf, alen0, bbuf, bstart, blen0, 0, nblocks)
  val vstart = g0int_mul_int(nblocks, 64)
  val total_len = ulit(total)
in
  if rem < 56 then let
    val ws = sha_pad_words(abuf, alen0, bbuf, bstart, blen0,
                           vstart, rem, 0, 64, total_len, 0)
  in
    sha_state_hex(sha_compress(st1, ws))
  end else let
    val ws0 = sha_pad_words(abuf, alen0, bbuf, bstart, blen0,
                            vstart, rem, 0, 128, total_len, 0)
    val st_a = sha_compress(st1, ws0)
    val ws1 = sha_pad_words(abuf, alen0, bbuf, bstart, blen0,
                            vstart, rem, 64, 128, total_len, 0)
  in
    sha_state_hex(sha_compress(st_a, ws1))
  end
end

implement sha256_hex_buf(buf, start, len) = let
  val empty = $SBF.stringbuf_make_nil(1)
  val out = sha256_hex_pair(empty, 0, buf, start, len)
  val () = $SBF.stringbuf_free(empty)
in
  out
end

implement sha256_hex_string(text) = let
  val n = sz2i(string0_length(text))
  val sbf = $SBF.stringbuf_make_nil(16)
  val _ = $SBF.stringbuf_insert_string(sbf, text)
  val out = sha256_hex_buf(sbf, 0, n)
  val () = $SBF.stringbuf_free(sbf)
in
  out
end
