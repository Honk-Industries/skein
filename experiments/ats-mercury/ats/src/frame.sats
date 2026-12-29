#include "share/atspre_staload.hats"
staload SBF = "libats/SATS/stringbuf.sats"

datatype FrameTail =
  | FrameTail_clean
  | FrameTail_torn of (ulint, string)
  | FrameTail_corrupt of (ulint, string)

typedef Frame = @{
  seq = ulint,
  meta_count = int,
  m0 = string, m1 = string, m2 = string, m3 = string, m4 = string,
  pstart = int, plen = int,
  sha = string
}

datatype FrameStep =
  | FrameStep_frame of (Frame, int)
  | FrameStep_tail of FrameTail

typedef FrameParseResult = @{
  frames = List0(Frame),
  taken = ulint,
  tail = FrameTail
}

fun frame_genesis(): string
fun frame_tail_kind(tail: FrameTail): string
fun frame_tail_offset(tail: FrameTail): ulint
fun frame_tail_detail(tail: FrameTail): string
fun frame_read_one
  (layout: string, buf: !$SBF.stringbuf, at: int, seq: ulint, prev: string): FrameStep
fun frame_parse_after
  (layout: string, buf: !$SBF.stringbuf, seq: ulint, prev: string): FrameParseResult
fun frame_parse(layout: string, buf: !$SBF.stringbuf): FrameParseResult

fun frame_digest
  (layout: string, seq: ulint,
   meta_count: int, m0: string, m1: string, m2: string, m3: string, m4: string,
   prev: string, buf: !$SBF.stringbuf, pstart: int, plen: int): string

fun frame_read_file(path: string, err: !$SBF.stringbuf): $SBF.stringbuf
fun frame_verify_blob
  (base_dir: string, expected_sha: string, expected_len: ulint,
   err: !$SBF.stringbuf): $SBF.stringbuf
fun frame_append_file
  (path: string, layout: string, seq: ulint, prev: string,
   payload: $SBF.stringbuf, err: !$SBF.stringbuf): string
fun frame_repair_torn_tail
  (path: string, layout: string, err: !$SBF.stringbuf): ulint
fun frame_file_sync_dir(dir: string, err: !$SBF.stringbuf): int
fun frame_ulint_to_string(n: ulint): string
fun frame_ascii_slice_string(buf: !$SBF.stringbuf, start: int, len: int): string
fun frame_utf8_valid(buf: !$SBF.stringbuf, start: int, len: int): bool
fun frame_buf_match_string
  (buf: !$SBF.stringbuf, at: int, pat: string, plen: int): bool
