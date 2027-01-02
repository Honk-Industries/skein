       IDENTIFICATION DIVISION.
       PROGRAM-ID. JOURNAL.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 JR-RAW-CAP PIC S9(9) COMP-5 VALUE 4194304.
       01 JR-RAW PIC X(4194304).
       01 JR-RAWLEN PIC S9(9) COMP-5.
       01 JR-BLOB-POOL PIC X(4194304).
       01 JR-BLOB-USED PIC S9(9) COMP-5.
       01 JR-JSON-TEXT PIC X(4194304).
       01 JR-STR PIC X(1048576).
       01 JR-STRMAX PIC S9(9) COMP-5 VALUE 1048576.
       01 JR-STRLEN PIC S9(9) COMP-5.
       01 JR-PATH PIC X(4096).
       01 JR-PATHLEN PIC S9(9) COMP-5.
       01 JR-DIR PIC X(4096).
       01 JR-DIRLEN PIC S9(9) COMP-5.
       01 JR-ERR PIC X(512).
       01 JR-TAILCODE PIC S9(4) COMP-5.
       01 JR-TAILOFF PIC S9(18).
       01 JR-TAILDETAIL PIC X(512).
       01 JR-REC-MAX PIC S9(9) COMP-5 VALUE 8192.
       01 JR-COUNT PIC S9(9) COMP-5.
       01 JR-RECS.
          05 JR-R OCCURS 8192.
             10 JR-RKIND PIC S9(4) COMP-5.
             10 JR-RAT-PRESENT PIC S9(4) COMP-5.
             10 JR-RAT PIC S9(18) COMP-5.
             10 JR-ROFF PIC S9(9) COMP-5.
             10 JR-RLEN PIC S9(9) COMP-5.
             10 JR-RPOOL PIC S9(4) COMP-5.
       01 JR-AT PIC S9(9) COMP-5.
       01 JR-SEQ PIC 9(18).
       01 JR-PREV PIC X(64).
       01 JR-LAST-SHA PIC X(64).
       01 JR-GENESIS PIC X(64) VALUE ALL "0".
       01 JR-NL PIC S9(9) COMP-5.
       01 JR-HDR-START PIC S9(9) COMP-5.
       01 JR-HDR-LEN PIC S9(9) COMP-5.
       01 JR-START PIC S9(9) COMP-5.
       01 JR-BODY-END PIC S9(9) COMP-5.
       01 JR-END PIC S9(9) COMP-5.
       01 JR-PLEN PIC S9(9) COMP-5.
       01 JR-SHA PIC X(64).
       01 JR-DIGEST PIC X(64).
       01 JR-PREFIX PIC X(128).
       01 JR-PREFIXLEN PIC S9(9) COMP-5.
       01 JR-HDR PIC X(512).
       01 JR-TOK-S PIC S9(9) COMP-5 OCCURS 8.
       01 JR-TOK-L PIC S9(9) COMP-5 OCCURS 8.
       01 JR-TOK-CNT PIC S9(9) COMP-5.
       01 JR-I PIC S9(9) COMP-5.
       01 JR-VI PIC S9(9) COMP-5.
       01 JR-J PIC S9(9) COMP-5.
       01 JR-K PIC S9(9) COMP-5.
       01 JR-CH PIC X.
       01 JR-ORD PIC S9(9) COMP-5.
       01 JR-TMP PIC S9(9) COMP-5.
       01 JR-TMP2 PIC S9(9) COMP-5.
       01 JR-FAIL PIC S9(4) COMP-5.
       01 JR-VFAIL PIC S9(4) COMP-5.
       01 JR-VMSG PIC X(256).
       01 JR-NODE PIC S9(9) COMP-5.
       01 JR-CHILD PIC S9(9) COMP-5.
       01 JR-CHILD2 PIC S9(9) COMP-5.
       01 JR-KEY PIC X(256).
       01 JR-KEYLEN PIC S9(9) COMP-5.
       01 JR-KEYFIX PIC X(256).
       01 JR-KIND-CHK PIC S9(4) COMP-5.
       01 JR-REQ PIC S9(4) COMP-5.
       01 JR-EXPECT PIC S9(4) COMP-5.
       01 JR-VAL PIC S9(18) COMP-5.
       01 JR-OK PIC S9(9) COMP-5.
       01 JR-TYPE PIC S9(9) COMP-5.
       01 JR-KIND PIC S9(4) COMP-5.
       01 JR-AT-PRESENT PIC S9(4) COMP-5.
       01 JR-AT-VAL PIC S9(18) COMP-5.
       01 JR-EF-CT PIC S9(9) COMP-5.
       01 JR-EFF.
          05 JR-E OCCURS 16384.
             10 JR-E-ID PIC X(256).
             10 JR-E-IDLEN PIC S9(9) COMP-5.
             10 JR-E-TYPE PIC S9(4) COMP-5.
             10 JR-E-DONE PIC S9(4) COMP-5.
             10 JR-E-USED PIC S9(4) COMP-5.
       01 JR-HASH PIC S9(9) COMP-5.
       01 JR-HSLOT PIC S9(9) COMP-5.
       01 JR-ASK.
          05 JR-A OCCURS 2048.
             10 JR-A-ID PIC X(256).
             10 JR-A-IDLEN PIC S9(9) COMP-5.
             10 JR-A-USED PIC S9(4) COMP-5.
       01 JR-ACTIVE PIC S9(4) COMP-5 VALUE 0.
       01 JR-ACT-ID PIC X(256).
       01 JR-ACT-IDLEN PIC S9(9) COMP-5.
       01 JR-ACT-KIND PIC S9(4) COMP-5.
       01 JR-ACT-CHOICES PIC S9(9) COMP-5.
       01 JR-ACT-TITLE PIC X(1024).
       01 JR-THREAD-EMPTY PIC S9(4) COMP-5 VALUE 1.
       01 JR-KIND-NAME PIC X(64).
       01 JR-KIND-NAMELEN PIC S9(9) COMP-5.
       01 JR-EFFECT-NAME PIC X(64).
       01 JR-EFFECT-NAMELEN PIC S9(9) COMP-5.
       01 JR-OUTCOME-NAME PIC X(64).
       01 JR-OUTCOME-NAMELEN PIC S9(9) COMP-5.
       01 JR-STATUS-NAME PIC X(64).
       01 JR-STATUS-NAMELEN PIC S9(9) COMP-5.
       01 JR-ENUM-NAME PIC X(128).
       01 JR-ENUM-LEN PIC S9(9) COMP-5.
       01 JR-SHA-HEXOK PIC S9(4) COMP-5.
       01 JR-ID-HEXOK PIC S9(4) COMP-5.
       01 JR-IS-PLAIN PIC S9(9) COMP-5.
       01 JR-FSIZE PIC S9(18) COMP-5.
       01 JR-BLOB-NAME PIC X(256).
       01 JR-BLOB-NAMELEN PIC S9(9) COMP-5.
       01 JR-BLOB-HEX PIC X(64).
       01 JR-BLOB-HEXOK PIC S9(4) COMP-5.
       01 JR-BLOB-LEN PIC 9(18).
       01 JR-BLOB-LEN2 PIC S9(18) COMP-5.
       01 JR-BLOB-ACT PIC S9(9) COMP-5.
       01 JR-BLOB-ISPLAIN PIC S9(9) COMP-5.
       01 JR-BLOB-RC PIC S9(9) COMP-5.
       01 JR-BLOB-PATH PIC X(4096).
       01 JR-BLOB-PATHLEN PIC S9(9) COMP-5.
       01 JR-BLOB-OFF PIC S9(9) COMP-5.
       01 JR-PAYLOAD-POOL PIC S9(4) COMP-5.
       01 JR-PAYLOAD-OFF PIC S9(9) COMP-5.
       01 JR-PAYLOAD-LEN PIC S9(9) COMP-5.
       01 JR-FRAME-SEQ PIC S9(18) COMP-5.
       01 JR-DETAIL PIC X(512).
       01 JR-DETAIL-LEN PIC S9(9) COMP-5.
       01 JR-SEQSTR PIC X(32).
       01 JR-SEQSTRLEN PIC S9(9) COMP-5.
       01 JR-TMPSTR PIC X(256).
       01 JR-TMPSTRLEN PIC S9(9) COMP-5.
       01 JR-TRAILER PIC X(70).
       01 JR-MARKER PIC X(69).
       01 JR-REM PIC S9(9) COMP-5.
       01 JR-TRIM-START PIC S9(9) COMP-5.
       01 JR-TRIM-END PIC S9(9) COMP-5.
       01 JR-ARRAY-CNT PIC S9(9) COMP-5.
       01 JR-ARRAY-IDX PIC S9(9) COMP-5.
       01 JR-ARRAY-ITEM PIC S9(9) COMP-5.
       01 JR-ENUM-OK PIC S9(4) COMP-5.
       01 JR-ASK-ID PIC X(256).
       01 JR-ASK-IDLEN PIC S9(9) COMP-5.
       01 JR-ASK-KIND PIC S9(4) COMP-5.
       01 JR-ASK-TITLE PIC X(1024).
       01 JR-ASK-TITLELEN PIC S9(9) COMP-5.
       01 JR-ASK-CHOICES PIC S9(9) COMP-5.
       01 JR-ASK-CHOICE-VAL PIC S9(18) COMP-5.
       01 JR-ASK-CHOICE-OK PIC S9(9) COMP-5.
       01 JR-ASK-TEXT PIC X(1048576).
       01 JR-ASK-TEXTLEN PIC S9(9) COMP-5.
       01 JR-HASHBUF PIC X(4194304).
       01 JR-HEX-CH PIC X.
       01 JR-HEX-OK PIC S9(4) COMP-5.
       01 JR-HDR-CHARS-OK PIC S9(4) COMP-5.
       01 JR-HDR-VALID PIC S9(4) COMP-5.
       01 JR-DIGITS-OK PIC S9(4) COMP-5.
       01 JR-DIGITS-VAL PIC S9(9) COMP-5.
       01 JR-I2 PIC S9(9) COMP-5.
       01 JR-J2 PIC S9(9) COMP-5.
       01 JR-KEY-ALLOWED-OK PIC S9(4) COMP-5.
       01 JR-STR-DIGITS-OK PIC S9(4) COMP-5.
       01 JR-E-FOUND PIC S9(4) COMP-5.
       01 JR-E-EMPTY PIC S9(4) COMP-5.
       01 JR-E-HSLOT PIC S9(9) COMP-5.
       01 JR-E-TYPE-VAL PIC S9(4) COMP-5.
       01 JR-A-FOUND PIC S9(4) COMP-5.
       01 JR-A-EMPTY PIC S9(4) COMP-5.
       01 JR-A-HSLOT PIC S9(9) COMP-5.
       01 JR-OUT-TYPE PIC S9(4) COMP-5.
       01 JR-BLANK PIC S9(4) COMP-5.
       01 JR-CHILD3 PIC S9(9) COMP-5.
       01 JR-SAVE1 PIC S9(9) COMP-5.
       01 JR-SAVE2 PIC S9(9) COMP-5.
       01 JR-ROOT-NODE PIC S9(9) COMP-5.
       01 JR-FMT-VAL PIC 9(18) COMP-5.
       01 JR-FMT-D PIC Z(17)9.
       01 JR-FMT-X PIC X(18).
       01 JR-S1 PIC X(18).
       01 JR-S2 PIC X(18).
       01 JR-S3 PIC X(18).
       01 JR-EMPTY PIC X VALUE SPACE.
       01 JR-JERR PIC X(32).
       01 JR-JERRPOS PIC S9(9) COMP-5.
       LINKAGE SECTION.
       01 L-DIR PIC X(4096).
       01 L-DIRLEN PIC S9(9) COMP-5.
       01 L-ERR PIC X(512).
       01 L-TAILCODE PIC S9(4) COMP-5.
       01 L-TAILOFF PIC S9(18) COMP-5.
       01 L-TAILDETAIL PIC X(512).
       01 L-COUNT PIC S9(9) COMP-5.
       01 L-INDEX PIC S9(9) COMP-5.
       01 L-KIND PIC S9(4) COMP-5.
       01 L-OUT PIC X(4194304).
       01 L-SHA PIC X(64).
       01 L-SEQ PIC S9(9) COMP-5.
       01 L-OUTMAX PIC S9(9) COMP-5.
       01 L-OUTLEN PIC S9(9) COMP-5.
       PROCEDURE DIVISION.
       ENTRY "JOURNAL-READ" USING L-DIR L-DIRLEN L-ERR L-TAILCODE
             L-TAILOFF L-TAILDETAIL.
           MOVE SPACES TO L-ERR L-TAILDETAIL
           MOVE 0 TO L-TAILCODE L-TAILOFF
           MOVE L-DIR(1:L-DIRLEN) TO JR-DIR(1:L-DIRLEN)
           MOVE L-DIRLEN TO JR-DIRLEN
           MOVE 0 TO JR-COUNT
           MOVE 0 TO JR-BLOB-USED
           MOVE 0 TO JR-FAIL
           MOVE 0 TO JR-ACTIVE
           MOVE 1 TO JR-THREAD-EMPTY
           PERFORM JR-CLEAR-TABLES
           PERFORM JR-BUILD-JOURNAL-PATH
           IF JR-FAIL = 1
              MOVE JR-ERR TO L-ERR
              GOBACK
           END-IF
           CALL "sp_file_size" USING JR-PATH JR-PATHLEN JR-FSIZE
             RETURNING JR-OK
           IF JR-OK NOT = 0
              MOVE JR-OK TO JR-FMT-VAL
              PERFORM JR-FMT
              STRING "read journal.hlog: error "
                FUNCTION TRIM(JR-FMT-X)
                DELIMITED BY SIZE INTO JR-ERR
              END-STRING
              MOVE JR-ERR TO L-ERR
              GOBACK
           END-IF
           IF JR-FSIZE > JR-RAW-CAP
              MOVE "resource_limit: journal larger than 4194304 bytes"
                TO JR-ERR
              MOVE JR-ERR TO L-ERR
              GOBACK
           END-IF
           CALL "sp_read_plain_file" USING JR-PATH JR-PATHLEN JR-RAW
             JR-RAW-CAP JR-RAWLEN JR-IS-PLAIN RETURNING JR-OK
           IF JR-OK NOT = 0
              MOVE JR-OK TO JR-FMT-VAL
              PERFORM JR-FMT
              STRING "read journal.hlog: error "
                FUNCTION TRIM(JR-FMT-X)
                DELIMITED BY SIZE INTO JR-ERR
              END-STRING
              MOVE JR-ERR TO L-ERR
              GOBACK
           END-IF
           IF JR-IS-PLAIN NOT = 1
              MOVE "read journal.hlog: not a regular file" TO JR-ERR
              MOVE JR-ERR TO L-ERR
              GOBACK
           END-IF
           MOVE 1 TO JR-AT
           MOVE 1 TO JR-SEQ
           MOVE JR-GENESIS TO JR-PREV
           MOVE JR-GENESIS TO JR-LAST-SHA
           PERFORM UNTIL JR-AT > JR-RAWLEN OR JR-FAIL = 1
              PERFORM JR-READ-FRAME
              IF JR-FAIL = 0 AND JR-TAILCODE NOT = 0
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF JR-FAIL = 1
              MOVE JR-ERR TO L-ERR
              GOBACK
           END-IF
           IF JR-COUNT > 0 AND JR-THREAD-EMPTY = 1
              MOVE "refused_corruption: a stored thread has no id"
                TO L-ERR
              GOBACK
           END-IF
           MOVE JR-TAILCODE TO L-TAILCODE
           MOVE JR-TAILOFF TO L-TAILOFF
           MOVE JR-TAILDETAIL TO L-TAILDETAIL
           GOBACK.

       ENTRY "JOURNAL-LAST-SHA" USING L-SHA.
           MOVE JR-LAST-SHA TO L-SHA
           GOBACK.

       ENTRY "JOURNAL-SEQ" USING L-SEQ.
           MOVE JR-COUNT TO L-SEQ
           GOBACK.

       ENTRY "JOURNAL-RECORD-COUNT" USING L-COUNT.
           MOVE JR-COUNT TO L-COUNT
           GOBACK.

       ENTRY "JOURNAL-RECORD-KIND" USING L-INDEX L-KIND.
           MOVE 0 TO L-KIND
           IF L-INDEX >= 1 AND L-INDEX <= JR-COUNT
              MOVE JR-RKIND(L-INDEX) TO L-KIND
           END-IF
           GOBACK.

       ENTRY "JOURNAL-RECORD-PAYLOAD" USING L-INDEX L-OUT L-OUTMAX
             L-OUTLEN L-ERR.
           MOVE 0 TO L-OUTLEN
           MOVE SPACES TO L-ERR
           IF L-INDEX < 1 OR L-INDEX > JR-COUNT
              MOVE "invalid_record_index" TO L-ERR
              GOBACK
           END-IF
           IF JR-RLEN(L-INDEX) > L-OUTMAX
              MOVE "string_too_long" TO L-ERR
              GOBACK
           END-IF
           IF JR-RPOOL(L-INDEX) = 0
              MOVE JR-RAW(JR-ROFF(L-INDEX):JR-RLEN(L-INDEX))
                TO L-OUT(1:JR-RLEN(L-INDEX))
           ELSE
              MOVE JR-BLOB-POOL(JR-ROFF(L-INDEX):
                   JR-RLEN(L-INDEX)) TO L-OUT(1:JR-RLEN(L-INDEX))
           END-IF
           MOVE JR-RLEN(L-INDEX) TO L-OUTLEN
           GOBACK.

       JR-FMT.
           MOVE JR-FMT-VAL TO JR-FMT-D
           MOVE JR-FMT-D TO JR-FMT-X
           EXIT.

       JR-SET-TORN-TAIL.
           MOVE 1 TO JR-TAILCODE
           COMPUTE JR-TAILOFF = JR-AT - 1
           MOVE JR-SEQ TO JR-FMT-VAL
           PERFORM JR-FMT
           MOVE JR-FMT-X TO JR-S1
           MOVE JR-TAILOFF TO JR-FMT-VAL
           PERFORM JR-FMT
           MOVE JR-FMT-X TO JR-S2
           MOVE SPACES TO JR-TAILDETAIL
           STRING "incomplete record at seq " FUNCTION TRIM(JR-S1)
             ", offset " FUNCTION TRIM(JR-S2)
             DELIMITED BY SIZE INTO JR-TAILDETAIL
           END-STRING
           EXIT.

       JR-CLEAR-TABLES.
           PERFORM VARYING JR-I FROM 1 BY 1 UNTIL JR-I > 16384
              MOVE 0 TO JR-E-USED(JR-I)
              MOVE 0 TO JR-E-IDLEN(JR-I)
              MOVE 0 TO JR-E-TYPE(JR-I)
              MOVE 0 TO JR-E-DONE(JR-I)
           END-PERFORM
           PERFORM VARYING JR-I FROM 1 BY 1 UNTIL JR-I > 2048
              MOVE 0 TO JR-A-USED(JR-I)
              MOVE 0 TO JR-A-IDLEN(JR-I)
           END-PERFORM
           EXIT.

       JR-BUILD-JOURNAL-PATH.
           IF JR-DIRLEN + 13 > 4096
              MOVE "resource_limit: path too long" TO JR-ERR
              MOVE 1 TO JR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE JR-DIR(1:JR-DIRLEN) TO JR-PATH(1:JR-DIRLEN)
           STRING "/journal.hlog" DELIMITED BY SIZE
             INTO JR-PATH(JR-DIRLEN + 1:13)
           END-STRING
           COMPUTE JR-PATHLEN = JR-DIRLEN + 13
           EXIT.

       JR-READ-FRAME.
           MOVE 0 TO JR-NL
           PERFORM VARYING JR-I FROM JR-AT BY 1 UNTIL JR-I > JR-RAWLEN
              IF JR-RAW(JR-I:1) = X"0A"
                 MOVE JR-I TO JR-NL
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF JR-NL = 0
              PERFORM JR-NO-NEWLINE
              EXIT PARAGRAPH
           END-IF
           MOVE JR-AT TO JR-HDR-START
           COMPUTE JR-HDR-LEN = JR-NL - JR-AT
           IF JR-HDR-LEN > 512
              MOVE "bad header" TO JR-DETAIL
              PERFORM JR-CORRUPT-FRAME
              EXIT PARAGRAPH
           END-IF
           MOVE JR-RAW(JR-HDR-START:JR-HDR-LEN)
             TO JR-HDR(1:JR-HDR-LEN)
           PERFORM JR-CHECK-HEADER-CHARS
           IF JR-HDR-CHARS-OK NOT = 1
              MOVE "bad header" TO JR-DETAIL
              PERFORM JR-CORRUPT-FRAME
              EXIT PARAGRAPH
           END-IF
           PERFORM JR-TOKENIZE-HEADER
           IF JR-TOK-CNT NOT = 5
              MOVE "bad header" TO JR-DETAIL
              PERFORM JR-CORRUPT-FRAME
              EXIT PARAGRAPH
           END-IF
           PERFORM JR-VALIDATE-HEADER
           IF JR-HDR-VALID NOT = 1
              MOVE "bad header" TO JR-DETAIL
              PERFORM JR-CORRUPT-FRAME
              EXIT PARAGRAPH
           END-IF
           COMPUTE JR-START = JR-NL + 1
           IF JR-PLEN = 0
              COMPUTE JR-BODY-END = JR-START - 1
           ELSE
              COMPUTE JR-BODY-END = JR-START + JR-PLEN - 1
           END-IF
           COMPUTE JR-END = JR-BODY-END + 70
           IF JR-END > JR-RAWLEN
              PERFORM JR-INCOMPLETE-FRAME
              EXIT PARAGRAPH
           END-IF
           PERFORM JR-CHECK-TRAILER
           IF JR-FAIL = 1 OR JR-TAILCODE NOT = 0
              EXIT PARAGRAPH
           END-IF
           PERFORM JR-CHECK-DIGEST
           IF JR-FAIL = 1 OR JR-TAILCODE NOT = 0
              EXIT PARAGRAPH
           END-IF
           MOVE JR-START TO JR-PAYLOAD-OFF
           MOVE JR-PLEN TO JR-PAYLOAD-LEN
           MOVE 0 TO JR-PAYLOAD-POOL
           IF JR-PLEN < 256
              IF JR-RAW(JR-START:8) = X"7B22626C6F62223A"
                 PERFORM JR-RESOLVE-BLOB
                 IF JR-FAIL = 1
                    EXIT PARAGRAPH
                 END-IF
              END-IF
           END-IF
           PERFORM JR-PARSE-RECORD
           IF JR-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE JR-SHA TO JR-PREV
           MOVE JR-SHA TO JR-LAST-SHA
           ADD 1 TO JR-SEQ
           ADD 1 TO JR-COUNT
           IF JR-COUNT > JR-REC-MAX
              MOVE "resource_limit: record_limit" TO JR-ERR
              MOVE 1 TO JR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE JR-PAYLOAD-OFF TO JR-ROFF(JR-COUNT)
           MOVE JR-PAYLOAD-LEN TO JR-RLEN(JR-COUNT)
           MOVE JR-PAYLOAD-POOL TO JR-RPOOL(JR-COUNT)
           MOVE JR-KIND TO JR-RKIND(JR-COUNT)
           MOVE JR-AT-PRESENT TO JR-RAT-PRESENT(JR-COUNT)
           MOVE JR-AT-VAL TO JR-RAT(JR-COUNT)
           COMPUTE JR-AT = JR-END + 1
           EXIT.

       JR-NO-NEWLINE.
           COMPUTE JR-HDR-LEN = JR-RAWLEN - JR-AT + 1
           IF JR-HDR-LEN > 512
              MOVE "malformed header" TO JR-DETAIL
              PERFORM JR-CORRUPT-FRAME
              EXIT PARAGRAPH
           END-IF
           MOVE JR-RAW(JR-AT:JR-HDR-LEN) TO JR-HDR(1:JR-HDR-LEN)
           PERFORM JR-CHECK-HEADER-CHARS
           IF JR-HDR-CHARS-OK NOT = 1
              MOVE "malformed header" TO JR-DETAIL
              PERFORM JR-CORRUPT-FRAME
              EXIT PARAGRAPH
           END-IF
           PERFORM JR-TOKENIZE-HEADER
           PERFORM JR-VALIDATE-TORN-HEADER
           IF JR-HDR-VALID = 1
              PERFORM JR-SET-TORN-TAIL
           ELSE
              MOVE "malformed header" TO JR-DETAIL
              PERFORM JR-CORRUPT-FRAME
           END-IF
           EXIT.

       JR-CORRUPT-FRAME.
           MOVE 2 TO JR-TAILCODE
           COMPUTE JR-TAILOFF = JR-AT - 1
           MOVE JR-SEQ TO JR-FMT-VAL
           PERFORM JR-FMT
           MOVE JR-FMT-X TO JR-S1
           MOVE JR-TAILOFF TO JR-FMT-VAL
           PERFORM JR-FMT
           MOVE JR-FMT-X TO JR-S2
           MOVE SPACES TO JR-TAILDETAIL
           STRING FUNCTION TRIM(JR-DETAIL) " at seq "
             FUNCTION TRIM(JR-S1) ", offset " FUNCTION TRIM(JR-S2)
             DELIMITED BY SIZE INTO JR-TAILDETAIL
           END-STRING
           EXIT.

       JR-CHECK-HEADER-CHARS.
           MOVE 1 TO JR-HDR-CHARS-OK
           PERFORM VARYING JR-I FROM 1 BY 1 UNTIL JR-I > JR-HDR-LEN
              MOVE JR-HDR(JR-I:1) TO JR-CH
              MOVE FUNCTION ORD(JR-CH) TO JR-ORD
              SUBTRACT 1 FROM JR-ORD
              IF JR-ORD < 32 OR JR-ORD > 126
                 MOVE 0 TO JR-HDR-CHARS-OK
                 EXIT PERFORM
              END-IF
           END-PERFORM
           EXIT.

       JR-TOKENIZE-HEADER.
           MOVE 0 TO JR-TOK-CNT
           MOVE 1 TO JR-I
           PERFORM UNTIL JR-I > JR-HDR-LEN
              IF JR-TOK-CNT >= 8
                 MOVE 0 TO JR-TOK-CNT
                 EXIT PARAGRAPH
              END-IF
              ADD 1 TO JR-TOK-CNT
              MOVE JR-I TO JR-TOK-S(JR-TOK-CNT)
              MOVE 0 TO JR-TOK-L(JR-TOK-CNT)
              PERFORM UNTIL JR-I > JR-HDR-LEN OR
                 JR-HDR(JR-I:1) = SPACE
                 ADD 1 TO JR-TOK-L(JR-TOK-CNT)
                 ADD 1 TO JR-I
              END-PERFORM
              IF JR-I <= JR-HDR-LEN
                 ADD 1 TO JR-I
              END-IF
           END-PERFORM
           EXIT.

       JR-VALIDATE-HEADER.
           MOVE 1 TO JR-HDR-VALID
           IF JR-TOK-L(1) NOT = 5
              MOVE 0 TO JR-HDR-VALID
              EXIT PARAGRAPH
           END-IF
           IF JR-HDR(JR-TOK-S(1):5) NOT = "HJNL2"
              MOVE 0 TO JR-HDR-VALID
              EXIT PARAGRAPH
           END-IF
           PERFORM JR-SEQ-TO-STRING
           IF JR-TOK-L(2) NOT = JR-SEQSTRLEN
              MOVE 0 TO JR-HDR-VALID
              EXIT PARAGRAPH
           END-IF
           IF JR-HDR(JR-TOK-S(2):JR-TOK-L(2)) NOT =
              JR-SEQSTR(1:JR-SEQSTRLEN)
              MOVE 0 TO JR-HDR-VALID
              EXIT PARAGRAPH
           END-IF
           MOVE JR-TOK-S(3) TO JR-I
           MOVE JR-TOK-L(3) TO JR-J
           PERFORM JR-PARSE-DIGITS
           IF JR-DIGITS-OK NOT = 1
              MOVE 0 TO JR-HDR-VALID
              EXIT PARAGRAPH
           END-IF
           MOVE JR-DIGITS-VAL TO JR-PLEN
           IF JR-TOK-L(4) NOT = 64
              MOVE 0 TO JR-HDR-VALID
              EXIT PARAGRAPH
           END-IF
           IF JR-HDR(JR-TOK-S(4):64) NOT = JR-PREV
              MOVE 0 TO JR-HDR-VALID
              EXIT PARAGRAPH
           END-IF
           IF JR-TOK-L(5) NOT = 64
              MOVE 0 TO JR-HDR-VALID
              EXIT PARAGRAPH
           END-IF
           MOVE JR-HDR(JR-TOK-S(5):64) TO JR-SHA
           PERFORM JR-CHECK-HEX64
           IF JR-SHA-HEXOK NOT = 1
              MOVE 0 TO JR-HDR-VALID
              EXIT PARAGRAPH
           END-IF
           EXIT.

       JR-VALIDATE-TORN-HEADER.
           MOVE 1 TO JR-HDR-VALID
           IF JR-TOK-CNT > 5
              MOVE 0 TO JR-HDR-VALID
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING JR-VI FROM 1 BY 1 UNTIL JR-VI > JR-TOK-CNT
              IF JR-VI = JR-TOK-CNT
                 PERFORM JR-TORN-TOKEN
              ELSE
                 PERFORM JR-FULL-TOKEN
              END-IF
              IF JR-HDR-VALID = 0
                 EXIT PARAGRAPH
              END-IF
           END-PERFORM
           EXIT.

       JR-FULL-TOKEN.
           EVALUATE JR-VI
              WHEN 1
                 IF JR-TOK-L(1) NOT = 5 OR
                    JR-HDR(JR-TOK-S(1):5) NOT = "HJNL2"
                    MOVE 0 TO JR-HDR-VALID
                 END-IF
              WHEN 2
                 PERFORM JR-SEQ-TO-STRING
                 IF JR-TOK-L(2) NOT = JR-SEQSTRLEN OR
                    JR-HDR(JR-TOK-S(2):JR-TOK-L(2)) NOT =
                    JR-SEQSTR(1:JR-SEQSTRLEN)
                    MOVE 0 TO JR-HDR-VALID
                 END-IF
              WHEN 3
                 MOVE JR-TOK-S(3) TO JR-I
                 MOVE JR-TOK-L(3) TO JR-J
                 PERFORM JR-PARSE-DIGITS
                 IF JR-DIGITS-OK NOT = 1
                    MOVE 0 TO JR-HDR-VALID
                 END-IF
              WHEN 4
                 IF JR-TOK-L(4) NOT = 64 OR
                    JR-HDR(JR-TOK-S(4):64) NOT = JR-PREV
                    MOVE 0 TO JR-HDR-VALID
                 END-IF
              WHEN 5
                 IF JR-TOK-L(5) NOT = 64
                    MOVE 0 TO JR-HDR-VALID
                 END-IF
                 IF JR-HDR-VALID = 1
                    MOVE JR-HDR(JR-TOK-S(5):64) TO JR-SHA
                    PERFORM JR-CHECK-HEX64
                    IF JR-SHA-HEXOK NOT = 1
                       MOVE 0 TO JR-HDR-VALID
                    END-IF
                 END-IF
           END-EVALUATE
           EXIT.

       JR-TORN-TOKEN.
           IF JR-TOK-L(JR-VI) = 0
              EXIT PARAGRAPH
           END-IF
           EVALUATE JR-VI
              WHEN 1
                 IF JR-TOK-L(1) > 5
                    MOVE 0 TO JR-HDR-VALID
                    EXIT PARAGRAPH
                 END-IF
                 MOVE "HJNL2" TO JR-TMPSTR
                 IF JR-HDR(JR-TOK-S(1):JR-TOK-L(1)) NOT =
                    JR-TMPSTR(1:JR-TOK-L(1))
                    MOVE 0 TO JR-HDR-VALID
                 END-IF
              WHEN 2
                 PERFORM JR-SEQ-TO-STRING
                 IF JR-TOK-L(2) > JR-SEQSTRLEN
                    MOVE 0 TO JR-HDR-VALID
                    EXIT PARAGRAPH
                 END-IF
                 IF JR-HDR(JR-TOK-S(2):JR-TOK-L(2)) NOT =
                    JR-SEQSTR(1:JR-TOK-L(2))
                    MOVE 0 TO JR-HDR-VALID
                 END-IF
              WHEN 3
                 MOVE JR-TOK-S(3) TO JR-I
                 MOVE JR-TOK-L(3) TO JR-J
                 PERFORM JR-PARSE-DIGITS
                 IF JR-DIGITS-OK NOT = 1
                    MOVE 0 TO JR-HDR-VALID
                 END-IF
              WHEN 4
                 IF JR-TOK-L(4) > 64
                    MOVE 0 TO JR-HDR-VALID
                    EXIT PARAGRAPH
                 END-IF
                 IF JR-HDR(JR-TOK-S(4):JR-TOK-L(4)) NOT =
                    JR-PREV(1:JR-TOK-L(4))
                    MOVE 0 TO JR-HDR-VALID
                 END-IF
              WHEN 5
                 IF JR-TOK-L(5) >= 64
                    MOVE 0 TO JR-HDR-VALID
                    EXIT PARAGRAPH
                 END-IF
                 MOVE JR-HDR(JR-TOK-S(5):JR-TOK-L(5))
                   TO JR-TMPSTR(1:JR-TOK-L(5))
                 MOVE JR-TOK-L(5) TO JR-TMPSTRLEN
                 PERFORM JR-CHECK-HEX-PARTIAL
                 IF JR-HEX-OK NOT = 1
                    MOVE 0 TO JR-HDR-VALID
                 END-IF
           END-EVALUATE
           EXIT.

       JR-SEQ-TO-STRING.
           MOVE JR-SEQ TO JR-FMT-VAL
           PERFORM JR-FMT
           MOVE JR-FMT-X TO JR-TMPSTR(1:18)
           MOVE 0 TO JR-I
           PERFORM VARYING JR-J FROM 1 BY 1 UNTIL JR-J > 18
              IF JR-I = 0 AND JR-TMPSTR(JR-J:1) NOT = SPACE
                 MOVE JR-J TO JR-I
              END-IF
           END-PERFORM
           MOVE SPACES TO JR-SEQSTR
           IF JR-I = 0
              MOVE 1 TO JR-SEQSTRLEN
              MOVE "0" TO JR-SEQSTR(1:1)
           ELSE
              COMPUTE JR-SEQSTRLEN = 19 - JR-I
              MOVE JR-TMPSTR(JR-I:JR-SEQSTRLEN)
                TO JR-SEQSTR(1:JR-SEQSTRLEN)
           END-IF
           EXIT.

       JR-PARSE-DIGITS.
           MOVE 1 TO JR-DIGITS-OK
           IF JR-J <= 0
              MOVE 0 TO JR-DIGITS-OK
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO JR-DIGITS-VAL
           PERFORM VARYING JR-K FROM 0 BY 1 UNTIL JR-K >= JR-J
              MOVE JR-HDR(JR-I + JR-K:1) TO JR-CH
              MOVE FUNCTION ORD(JR-CH) TO JR-ORD
              SUBTRACT 1 FROM JR-ORD
              IF JR-ORD < 48 OR JR-ORD > 57
                 MOVE 0 TO JR-DIGITS-OK
                 EXIT PARAGRAPH
              END-IF
              IF JR-DIGITS-VAL > 999999999
                 MOVE 0 TO JR-DIGITS-OK
                 EXIT PARAGRAPH
              END-IF
              COMPUTE JR-DIGITS-VAL =
                 JR-DIGITS-VAL * 10 + JR-ORD - 48
              IF JR-DIGITS-VAL > 999999999
                 MOVE 0 TO JR-DIGITS-OK
                 EXIT PARAGRAPH
              END-IF
           END-PERFORM
           EXIT.

       JR-CHECK-HEX64.
           MOVE 1 TO JR-SHA-HEXOK
           PERFORM VARYING JR-I FROM 1 BY 1 UNTIL JR-I > 64
              MOVE JR-SHA(JR-I:1) TO JR-CH
              MOVE FUNCTION ORD(JR-CH) TO JR-ORD
              SUBTRACT 1 FROM JR-ORD
              IF NOT ((JR-ORD >= 48 AND JR-ORD <= 57) OR
                 (JR-ORD >= 65 AND JR-ORD <= 70) OR
                 (JR-ORD >= 97 AND JR-ORD <= 102))
                 MOVE 0 TO JR-SHA-HEXOK
                 EXIT PERFORM
              END-IF
           END-PERFORM
           EXIT.

       JR-CHECK-BLOB-HEX.
           MOVE 1 TO JR-BLOB-HEXOK
           PERFORM VARYING JR-I FROM 1 BY 1 UNTIL JR-I > 64
              MOVE JR-BLOB-HEX(JR-I:1) TO JR-CH
              MOVE FUNCTION ORD(JR-CH) TO JR-ORD
              SUBTRACT 1 FROM JR-ORD
              IF NOT ((JR-ORD >= 48 AND JR-ORD <= 57) OR
                 (JR-ORD >= 65 AND JR-ORD <= 70) OR
                 (JR-ORD >= 97 AND JR-ORD <= 102))
                 MOVE 0 TO JR-BLOB-HEXOK
                 EXIT PERFORM
              END-IF
           END-PERFORM
           EXIT.

       JR-CHECK-HEX-PARTIAL.
           MOVE 1 TO JR-HEX-OK
           PERFORM VARYING JR-I FROM 1 BY 1 UNTIL JR-I > JR-TMPSTRLEN
              MOVE JR-TMPSTR(JR-I:1) TO JR-CH
              MOVE FUNCTION ORD(JR-CH) TO JR-ORD
              SUBTRACT 1 FROM JR-ORD
              IF NOT ((JR-ORD >= 48 AND JR-ORD <= 57) OR
                 (JR-ORD >= 65 AND JR-ORD <= 70) OR
                 (JR-ORD >= 97 AND JR-ORD <= 102))
                 MOVE 0 TO JR-HEX-OK
                 EXIT PERFORM
              END-IF
           END-PERFORM
           EXIT.

       JR-INCOMPLETE-FRAME.
           STRING X"0A" "END " JR-SHA X"0A" DELIMITED BY SIZE
             INTO JR-TRAILER
           END-STRING
           MOVE JR-TRAILER(2:69) TO JR-MARKER
           IF JR-BODY-END >= JR-RAWLEN
              PERFORM VARYING JR-I FROM JR-START BY 1
                 UNTIL JR-I + 68 > JR-RAWLEN
                 IF JR-RAW(JR-I:69) = JR-MARKER
                    MOVE "length contradicts a complete trailer"
                      TO JR-DETAIL
                    PERFORM JR-CORRUPT-FRAME
                    EXIT PARAGRAPH
                 END-IF
              END-PERFORM
              PERFORM JR-SET-TORN-TAIL
              EXIT PARAGRAPH
           END-IF
           COMPUTE JR-REM = JR-RAWLEN - JR-BODY-END
           IF JR-RAW(JR-BODY-END + 1:JR-REM) NOT =
              JR-TRAILER(1:JR-REM)
              MOVE "damaged record before an unfinished trailer"
                TO JR-DETAIL
              PERFORM JR-CORRUPT-FRAME
              EXIT PARAGRAPH
           END-IF
           PERFORM JR-COMPUTE-FRAME-DIGEST
           IF JR-DIGEST NOT = JR-SHA
              MOVE "damaged record before an unfinished trailer"
                TO JR-DETAIL
              PERFORM JR-CORRUPT-FRAME
              EXIT PARAGRAPH
           END-IF
           PERFORM JR-SET-TORN-TAIL
           EXIT.

       JR-CHECK-TRAILER.
           STRING X"0A" "END " JR-SHA X"0A" DELIMITED BY SIZE
             INTO JR-TRAILER
           END-STRING
           IF JR-RAW(JR-BODY-END + 1:70) NOT = JR-TRAILER
              MOVE "trailer mismatch" TO JR-DETAIL
              PERFORM JR-CORRUPT-FRAME
           END-IF
           EXIT.

       JR-COMPUTE-FRAME-DIGEST.
           MOVE SPACES TO JR-PREFIX
           STRING "HJNL2|" JR-SEQSTR(1:JR-SEQSTRLEN) "|"
             JR-PREV "|"
             DELIMITED BY SIZE INTO JR-PREFIX
           END-STRING
           MOVE 0 TO JR-PREFIXLEN
           PERFORM VARYING JR-I FROM 1 BY 1 UNTIL JR-I > 128
              IF JR-PREFIX(JR-I:1) = SPACE
                 EXIT PERFORM
              END-IF
              ADD 1 TO JR-PREFIXLEN
           END-PERFORM
           IF JR-PLEN > 0
              CALL "sp_sha256" USING JR-PREFIX JR-PREFIXLEN
                JR-RAW(JR-START:JR-PLEN) JR-PLEN JR-DIGEST
           ELSE
              MOVE 0 TO JR-TMP
              CALL "sp_sha256" USING JR-EMPTY JR-PREFIXLEN
                JR-PREFIX JR-TMP JR-DIGEST
           END-IF
           EXIT.

       JR-CHECK-DIGEST.
           PERFORM JR-COMPUTE-FRAME-DIGEST
           IF JR-DIGEST NOT = JR-SHA
              MOVE "SHA-256 mismatch" TO JR-DETAIL
              PERFORM JR-CORRUPT-FRAME
           END-IF
           EXIT.

       JR-RESOLVE-BLOB.
           MOVE JR-RAW(JR-START:JR-PLEN) TO JR-JSON-TEXT(1:JR-PLEN)
           CALL "JSON-PARSE" USING JR-JSON-TEXT JR-PLEN JR-NODE
             JR-JERR JR-JERRPOS
           IF JR-NODE = 0
              STRING "refused_corruption: record " JR-SEQ
                ": invalid blob reference"
                DELIMITED BY SIZE INTO JR-ERR
              END-STRING
              MOVE 1 TO JR-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING JR-NODE JR-TYPE
           IF JR-TYPE NOT = 1
              MOVE "refused_corruption: invalid blob reference"
                TO JR-ERR
              MOVE 1 TO JR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE 35 TO JR-KIND-CHK
           PERFORM JR-CHECK-OBJECT-KEYS
           IF JR-VFAIL = 1
              STRING "refused_corruption: record " JR-SEQ ": "
                FUNCTION TRIM(JR-VMSG)
                DELIMITED BY SIZE INTO JR-ERR
              END-STRING
              MOVE 1 TO JR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE "blob" TO JR-KEY
           MOVE 4 TO JR-KEYLEN
           MOVE 1 TO JR-REQ
           MOVE 3 TO JR-EXPECT
           PERFORM JR-FIELD
           IF JR-VFAIL = 1
              MOVE "refused_corruption: invalid blob reference"
                TO JR-ERR
              MOVE 1 TO JR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE JR-STR(1:JR-STRLEN) TO JR-BLOB-NAME
           MOVE JR-STRLEN TO JR-BLOB-NAMELEN
           MOVE "len" TO JR-KEY
           MOVE 3 TO JR-KEYLEN
           MOVE 1 TO JR-REQ
           MOVE 4 TO JR-EXPECT
           PERFORM JR-FIELD
           IF JR-VFAIL = 1
              MOVE "refused_corruption: invalid blob reference"
                TO JR-ERR
              MOVE 1 TO JR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE JR-VAL TO JR-BLOB-LEN
           PERFORM JR-VERIFY-BLOB
           IF JR-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           EXIT.

       JR-VERIFY-BLOB.
           MOVE 1 TO JR-BLOB-ISPLAIN
           IF JR-BLOB-LEN > 4194304
              STRING "resource_limit: blob size " JR-BLOB-LEN
                DELIMITED BY SIZE INTO JR-ERR
              END-STRING
              MOVE 1 TO JR-FAIL
              EXIT PARAGRAPH
           END-IF
           IF JR-BLOB-NAMELEN NOT = 64
              STRING "refused_dangling_blob (seq=" JR-SEQ
                "): invalid blob sha256"
                DELIMITED BY SIZE INTO JR-ERR
              END-STRING
              MOVE 1 TO JR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE JR-BLOB-NAME(1:64) TO JR-BLOB-HEX
           PERFORM JR-CHECK-BLOB-HEX
           IF JR-BLOB-HEXOK NOT = 1
              STRING "refused_dangling_blob (seq=" JR-SEQ
                "): invalid blob sha256"
                DELIMITED BY SIZE INTO JR-ERR
              END-STRING
              MOVE 1 TO JR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE JR-DIR(1:JR-DIRLEN) TO JR-BLOB-PATH(1:JR-DIRLEN)
           STRING "/blobs/" JR-BLOB-NAME(1:JR-BLOB-NAMELEN)
             DELIMITED BY SIZE INTO JR-BLOB-PATH(JR-DIRLEN + 1:71)
           END-STRING
           COMPUTE JR-BLOB-PATHLEN = JR-DIRLEN + 71
           ADD 1 TO JR-BLOB-LEN GIVING JR-BLOB-ACT
           IF JR-BLOB-ACT > 4194304
              MOVE 4194304 TO JR-BLOB-ACT
           END-IF
           MOVE JR-BLOB-LEN TO JR-BLOB-LEN2
           CALL "sp_read_plain_file" USING JR-BLOB-PATH
             JR-BLOB-PATHLEN JR-BLOB-POOL(1:4194304)
             JR-BLOB-ACT JR-BLOB-RC JR-BLOB-ISPLAIN
             RETURNING JR-OK
           IF JR-OK NOT = 0 OR JR-BLOB-ISPLAIN NOT = 1
              MOVE JR-OK TO JR-FMT-VAL
              PERFORM JR-FMT
              STRING "refused_dangling_blob (seq=" JR-SEQ
                "): dangling blob " JR-BLOB-NAME(1:64)
                ": error " FUNCTION TRIM(JR-FMT-X)
                DELIMITED BY SIZE INTO JR-ERR
              END-STRING
              MOVE 1 TO JR-FAIL
              EXIT PARAGRAPH
           END-IF
           IF JR-BLOB-RC NOT = JR-BLOB-LEN
              MOVE JR-BLOB-RC TO JR-FMT-VAL
              PERFORM JR-FMT
              MOVE JR-FMT-X TO JR-S1
              STRING "blob length mismatch for "
                JR-BLOB-NAME(1:64) ": expected " JR-BLOB-LEN
                ", got " FUNCTION TRIM(JR-S1)
                DELIMITED BY SIZE INTO JR-TMPSTR
              END-STRING
              IF JR-BLOB-RC > JR-BLOB-LEN
                 STRING "refused_dangling_blob (seq=" JR-SEQ
                   "): " FUNCTION TRIM(JR-TMPSTR) " or more"
                   DELIMITED BY SIZE INTO JR-ERR
                 END-STRING
              ELSE
                 STRING "refused_dangling_blob (seq=" JR-SEQ
                   "): " FUNCTION TRIM(JR-TMPSTR)
                   DELIMITED BY SIZE INTO JR-ERR
                 END-STRING
              END-IF
              MOVE 1 TO JR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO JR-TMP
           CALL "sp_sha256" USING JR-PREFIX JR-TMP
             JR-BLOB-POOL JR-BLOB-RC JR-DIGEST
           IF JR-DIGEST NOT = JR-BLOB-NAME(1:64)
              STRING "refused_dangling_blob (seq=" JR-SEQ
                "): blob digest mismatch: expected "
                JR-BLOB-NAME(1:64) ", got " JR-DIGEST
                DELIMITED BY SIZE INTO JR-ERR
              END-STRING
              MOVE 1 TO JR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO JR-PAYLOAD-POOL
           COMPUTE JR-PAYLOAD-OFF = JR-BLOB-USED + 1
           MOVE JR-BLOB-RC TO JR-PAYLOAD-LEN
           IF JR-BLOB-USED + JR-BLOB-RC > 4194304
              MOVE "resource_limit: blob_pool" TO JR-ERR
              MOVE 1 TO JR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE JR-BLOB-POOL(1:JR-BLOB-RC)
             TO JR-BLOB-POOL(JR-BLOB-USED + 1:JR-BLOB-RC)
           ADD JR-BLOB-RC TO JR-BLOB-USED
           EXIT.

       JR-PARSE-RECORD.
           IF JR-PAYLOAD-POOL = 0
              MOVE JR-RAW(JR-PAYLOAD-OFF:JR-PAYLOAD-LEN)
                TO JR-JSON-TEXT(1:JR-PAYLOAD-LEN)
           ELSE
              MOVE JR-BLOB-POOL(JR-PAYLOAD-OFF:JR-PAYLOAD-LEN)
                TO JR-JSON-TEXT(1:JR-PAYLOAD-LEN)
           END-IF
           CALL "JSON-PARSE" USING JR-JSON-TEXT JR-PAYLOAD-LEN
             JR-NODE JR-JERR JR-JERRPOS
           IF JR-NODE = 0
              STRING "refused_corruption: record " JR-SEQ
                ": invalid JSON: " FUNCTION TRIM(JR-JERR)
                DELIMITED BY SIZE INTO JR-ERR
              END-STRING
              MOVE 1 TO JR-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING JR-NODE JR-TYPE
           IF JR-TYPE NOT = 1
              MOVE "refused_corruption: record is not an object"
                TO JR-ERR
              MOVE 1 TO JR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE JR-NODE TO JR-ROOT-NODE
           PERFORM JR-EXTRACT-STAMP
           IF JR-VFAIL = 1
              STRING "refused_corruption: record " JR-SEQ ": "
                FUNCTION TRIM(JR-VMSG)
                DELIMITED BY SIZE INTO JR-ERR
              END-STRING
              MOVE 1 TO JR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE "kind" TO JR-KEY
           MOVE 4 TO JR-KEYLEN
           PERFORM JR-LOOKUP-KEY
           IF JR-CHILD = 0
              MOVE "missing field `kind`" TO JR-VMSG
              MOVE 1 TO JR-VFAIL
           ELSE
              CALL "JSON-GET-STRING" USING JR-CHILD JR-STR
                JR-STRMAX JR-STRLEN JR-JERR
              IF FUNCTION TRIM(JR-JERR) NOT = SPACES
                 MOVE "field `kind`: expected string" TO JR-VMSG
                 MOVE 1 TO JR-VFAIL
              END-IF
           END-IF
           IF JR-VFAIL = 1
              STRING "refused_corruption: record " JR-SEQ ": "
                FUNCTION TRIM(JR-VMSG)
                DELIMITED BY SIZE INTO JR-ERR
              END-STRING
              MOVE 1 TO JR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE JR-STR(1:JR-STRLEN) TO JR-KIND-NAME
           MOVE JR-STRLEN TO JR-KIND-NAMELEN
           PERFORM JR-MAP-KIND
           IF JR-KIND = 0
              STRING "refused_corruption: record " JR-SEQ
                ": unknown record kind " JR-KIND-NAME(1:JR-KIND-NAMELEN)
                DELIMITED BY SIZE INTO JR-ERR
              END-STRING
              MOVE 1 TO JR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE JR-KIND TO JR-KIND-CHK
           PERFORM JR-CHECK-OBJECT-KEYS
           IF JR-VFAIL = 1
              STRING "refused_corruption: record " JR-SEQ ": "
                FUNCTION TRIM(JR-VMSG)
                DELIMITED BY SIZE INTO JR-ERR
              END-STRING
              MOVE 1 TO JR-FAIL
              EXIT PARAGRAPH
           END-IF
           PERFORM JR-VALIDATE-KIND
           IF JR-VFAIL = 1
              STRING "refused_corruption: record " JR-SEQ ": "
                FUNCTION TRIM(JR-VMSG)
                DELIMITED BY SIZE INTO JR-ERR
              END-STRING
              MOVE 1 TO JR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE JR-ROOT-NODE TO JR-NODE
           PERFORM JR-CHECK-THREAD
           IF JR-VFAIL = 1
              STRING "refused_corruption: record " JR-SEQ ": "
                FUNCTION TRIM(JR-VMSG)
                DELIMITED BY SIZE INTO JR-ERR
              END-STRING
              MOVE 1 TO JR-FAIL
              EXIT PARAGRAPH
           END-IF
           EXIT.

       JR-EXTRACT-STAMP.
           MOVE 0 TO JR-AT-PRESENT
           MOVE 0 TO JR-AT-VAL
           MOVE "at" TO JR-KEY
           MOVE 2 TO JR-KEYLEN
           PERFORM JR-LOOKUP-KEY
           IF JR-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING JR-CHILD JR-TYPE
           IF JR-TYPE = 7
              EXIT PARAGRAPH
           END-IF
           IF JR-TYPE NOT = 4
              MOVE "invalid `at` timestamp" TO JR-VMSG
              MOVE 1 TO JR-VFAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-GET-INT" USING JR-CHILD JR-VAL JR-OK
           IF JR-OK NOT = 1 OR JR-VAL < 0
              MOVE "invalid `at` timestamp" TO JR-VMSG
              MOVE 1 TO JR-VFAIL
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO JR-AT-PRESENT
           MOVE JR-VAL TO JR-AT-VAL
           EXIT.

       JR-MAP-KIND.
           MOVE 0 TO JR-KIND
           EVALUATE JR-KIND-NAME(1:JR-KIND-NAMELEN)
              WHEN "open" MOVE 1 TO JR-KIND
              WHEN "terms" MOVE 2 TO JR-KIND
              WHEN "say" MOVE 3 TO JR-KIND
              WHEN "intent" MOVE 4 TO JR-KIND
              WHEN "receipt" MOVE 5 TO JR-KIND
              WHEN "not_copied" MOVE 6 TO JR-KIND
              WHEN "changed" MOVE 7 TO JR-KIND
              WHEN "page" MOVE 8 TO JR-KIND
              WHEN "search" MOVE 9 TO JR-KIND
              WHEN "undone" MOVE 10 TO JR-KIND
              WHEN "shortened" MOVE 11 TO JR-KIND
              WHEN "end" MOVE 12 TO JR-KIND
              WHEN "ask" MOVE 13 TO JR-KIND
              WHEN "answer" MOVE 14 TO JR-KIND
              WHEN "withdraw" MOVE 15 TO JR-KIND
           END-EVALUATE
           EXIT.

       JR-CHECK-OBJECT-KEYS.
           MOVE 0 TO JR-VFAIL
           MOVE SPACES TO JR-VMSG
           CALL "JSON-OBJECT-COUNT" USING JR-NODE JR-ARRAY-CNT
           PERFORM VARYING JR-ARRAY-IDX FROM 1 BY 1
              UNTIL JR-ARRAY-IDX > JR-ARRAY-CNT
              CALL "JSON-OBJECT-AT" USING JR-NODE JR-ARRAY-IDX
                JR-ARRAY-ITEM
              CALL "JSON-GET-KEY" USING JR-ARRAY-ITEM JR-STR
                JR-STRMAX JR-STRLEN JR-JERR
              IF JR-STRLEN > 256
                 MOVE "unknown field" TO JR-VMSG
                 MOVE 1 TO JR-VFAIL
                 EXIT PERFORM
              END-IF
              MOVE SPACES TO JR-KEYFIX
              MOVE JR-STR(1:JR-STRLEN) TO JR-KEYFIX(1:JR-STRLEN)
              IF JR-KEYFIX(1:JR-STRLEN) = "at"
                 CONTINUE
              ELSE
                 PERFORM JR-KEY-ALLOWED
                 IF JR-KEY-ALLOWED-OK NOT = 1
                    MOVE SPACES TO JR-VMSG
                    STRING "unknown field `"
                      JR-STR(1:JR-STRLEN) "`"
                      DELIMITED BY SIZE INTO JR-VMSG
                    END-STRING
                    MOVE 1 TO JR-VFAIL
                    EXIT PERFORM
                 END-IF
              END-IF
           END-PERFORM
           EXIT.

       JR-KEY-ALLOWED.
           MOVE 0 TO JR-KEY-ALLOWED-OK
           EVALUATE JR-KIND-CHK
              WHEN 1
                 EVALUATE JR-KEYFIX
                    WHEN "kind" WHEN "thread" WHEN "renderer"
                    WHEN "unix_ms" WHEN "role" WHEN "version"
                    WHEN "forked_from"
                       MOVE 1 TO JR-KEY-ALLOWED-OK
                 END-EVALUATE
              WHEN 2
                 EVALUATE JR-KEYFIX
                    WHEN "kind" WHEN "folder" WHEN "system"
                    WHEN "tool_guidance" WHEN "reads" WHEN "writes"
                    WHEN "web" WHEN "search" WHEN "delegation"
                    WHEN "delegation_pinned" WHEN "mcp" WHEN "tools"
                    WHEN "origin" WHEN "view_notice" WHEN "route"
                       MOVE 1 TO JR-KEY-ALLOWED-OK
                 END-EVALUATE
              WHEN 3
                 EVALUATE JR-KEYFIX
                    WHEN "kind" WHEN "text" WHEN "by" WHEN "piped"
                    WHEN "pictures" WHEN "note" WHEN "with"
                    WHEN "offers" WHEN "after"
                       MOVE 1 TO JR-KEY-ALLOWED-OK
                 END-EVALUATE
              WHEN 4
                 EVALUATE JR-KEYFIX
                    WHEN "kind" WHEN "id" WHEN "effect"
                       MOVE 1 TO JR-KEY-ALLOWED-OK
                 END-EVALUATE
              WHEN 5
                 EVALUATE JR-KEYFIX
                    WHEN "kind" WHEN "id" WHEN "duration_ms"
                    WHEN "outcome"
                       MOVE 1 TO JR-KEY-ALLOWED-OK
                 END-EVALUATE
              WHEN 6
                 EVALUATE JR-KEYFIX
                    WHEN "kind" WHEN "files" WHEN "bytes"
                       MOVE 1 TO JR-KEY-ALLOWED-OK
                 END-EVALUATE
              WHEN 7
                 EVALUATE JR-KEYFIX
                    WHEN "kind" WHEN "id" WHEN "files" WHEN "doubt"
                    WHEN "ignored" WHEN "lost"
                       MOVE 1 TO JR-KEY-ALLOWED-OK
                 END-EVALUATE
              WHEN 8
                 EVALUATE JR-KEYFIX
                    WHEN "kind" WHEN "id" WHEN "number" WHEN "way"
                    WHEN "read_at" WHEN "shared" WHEN "sha256"
                    WHEN "bytes" WHEN "hidden" WHEN "dated"
                    WHEN "title" WHEN "text" WHEN "links"
                       MOVE 1 TO JR-KEY-ALLOWED-OK
                 END-EVALUATE
              WHEN 9
                 EVALUATE JR-KEYFIX
                    WHEN "kind" WHEN "id" WHEN "number" WHEN "by"
                    WHEN "queries" WHEN "goal" WHEN "asked_at"
                    WHEN "shared" WHEN "pages" WHEN "text" WHEN "links"
                       MOVE 1 TO JR-KEY-ALLOWED-OK
                 END-EVALUATE
              WHEN 10
                 EVALUATE JR-KEYFIX
                    WHEN "kind" WHEN "files" WHEN "asked"
                    WHEN "commands"
                       MOVE 1 TO JR-KEY-ALLOWED-OK
                 END-EVALUATE
              WHEN 11
                 EVALUATE JR-KEYFIX
                    WHEN "kind" WHEN "kept"
                       MOVE 1 TO JR-KEY-ALLOWED-OK
                 END-EVALUATE
              WHEN 12
                 EVALUATE JR-KEYFIX
                    WHEN "kind" WHEN "why" WHEN "detail"
                       MOVE 1 TO JR-KEY-ALLOWED-OK
                 END-EVALUATE
              WHEN 13
                 EVALUATE JR-KEYFIX
                    WHEN "kind" WHEN "id" WHEN "ask_kind" WHEN "title"
                    WHEN "facts" WHEN "choices" WHEN "waits"
                    WHEN "tool_intent_id"
                       MOVE 1 TO JR-KEY-ALLOWED-OK
                 END-EVALUATE
              WHEN 14
                 EVALUATE JR-KEYFIX
                    WHEN "kind" WHEN "id" WHEN "choice" WHEN "text"
                    WHEN "granted"
                       MOVE 1 TO JR-KEY-ALLOWED-OK
                 END-EVALUATE
              WHEN 15
                 EVALUATE JR-KEYFIX
                    WHEN "kind" WHEN "id" WHEN "why"
                       MOVE 1 TO JR-KEY-ALLOWED-OK
                 END-EVALUATE
              WHEN 20
                 EVALUATE JR-KEYFIX
                    WHEN "name" WHEN "base_url" WHEN "model"
                    WHEN "billing" WHEN "providers" WHEN "effort"
                    WHEN "effort_pinned" WHEN "tier" WHEN "key_file"
                    WHEN "only_from" WHEN "only_as" WHEN "settings"
                       MOVE 1 TO JR-KEY-ALLOWED-OK
                 END-EVALUATE
              WHEN 21
                 EVALUATE JR-KEYFIX
                    WHEN "effect" WHEN "api" WHEN "base_url"
                    WHEN "billing" WHEN "system" WHEN "params"
                    WHEN "request_sha256" WHEN "price" WHEN "reserved"
                       MOVE 1 TO JR-KEY-ALLOWED-OK
                 END-EVALUATE
              WHEN 22
                 EVALUATE JR-KEYFIX
                    WHEN "effect" WHEN "function" WHEN "id"
                    WHEN "type"
                       MOVE 1 TO JR-KEY-ALLOWED-OK
                 END-EVALUATE
              WHEN 23
                 EVALUATE JR-KEYFIX
                    WHEN "effect" WHEN "by" WHEN "url" WHEN "body"
                    WHEN "price_usd"
                       MOVE 1 TO JR-KEY-ALLOWED-OK
                 END-EVALUATE
              WHEN 24
                 EVALUATE JR-KEYFIX
                    WHEN "effect" WHEN "url"
                       MOVE 1 TO JR-KEY-ALLOWED-OK
                 END-EVALUATE
              WHEN 25
                 EVALUATE JR-KEYFIX
                    WHEN "outcome" WHEN "status" WHEN "http_status"
                    WHEN "response_provider" WHEN "response_model"
                    WHEN "response_effort" WHEN "response_tier"
                    WHEN "response_id" WHEN "prompt_tokens"
                    WHEN "cached_tokens" WHEN "cache_write_tokens"
                    WHEN "completion_tokens" WHEN "reasoning_tokens"
                    WHEN "billing" WHEN "text" WHEN "tool_calls"
                    WHEN "items" WHEN "request_id" WHEN "again_in"
                    WHEN "raw" WHEN "error"
                       MOVE 1 TO JR-KEY-ALLOWED-OK
                 END-EVALUATE
              WHEN 26
                 EVALUATE JR-KEYFIX
                    WHEN "outcome" WHEN "status" WHEN "reason"
                    WHEN "cost_picos" WHEN "reported_cost_picos"
                       MOVE 1 TO JR-KEY-ALLOWED-OK
                 END-EVALUATE
              WHEN 27
                 EVALUATE JR-KEYFIX
                    WHEN "outcome" WHEN "ran" WHEN "error"
                    WHEN "content" WHEN "used"
                       MOVE 1 TO JR-KEY-ALLOWED-OK
                 END-EVALUATE
              WHEN 28
                 EVALUATE JR-KEYFIX
                    WHEN "user_us" WHEN "system_us"
                    WHEN "peak_rss_bytes"
                       MOVE 1 TO JR-KEY-ALLOWED-OK
                 END-EVALUATE
              WHEN 29
                 EVALUATE JR-KEYFIX
                    WHEN "outcome" WHEN "sent" WHEN "http_status"
                    WHEN "search" WHEN "counted" WHEN "error"
                       MOVE 1 TO JR-KEY-ALLOWED-OK
                 END-EVALUATE
              WHEN 30
                 EVALUATE JR-KEYFIX
                    WHEN "outcome" WHEN "sent" WHEN "error"
                       MOVE 1 TO JR-KEY-ALLOWED-OK
                 END-EVALUATE
              WHEN 31
                 EVALUATE JR-KEYFIX
                    WHEN "path" WHEN "before" WHEN "after"
                    WHEN "added" WHEN "removed" WHEN "patch"
                       MOVE 1 TO JR-KEY-ALLOWED-OK
                 END-EVALUATE
              WHEN 32
                 EVALUATE JR-KEYFIX
                    WHEN "blob" WHEN "len" WHEN "mode"
                       MOVE 1 TO JR-KEY-ALLOWED-OK
                 END-EVALUATE
              WHEN 33
                 EVALUATE JR-KEYFIX
                    WHEN "from" WHEN "like"
                       MOVE 1 TO JR-KEY-ALLOWED-OK
                 END-EVALUATE
              WHEN 34
                 EVALUATE JR-KEYFIX
                    WHEN "input_usd" WHEN "cached_input_usd"
                    WHEN "cache_write_usd" WHEN "output_usd"
                    WHEN "request_usd" WHEN "conditional" WHEN "also"
                    WHEN "checked_on"
                       MOVE 1 TO JR-KEY-ALLOWED-OK
                 END-EVALUATE
              WHEN 35
                 EVALUATE JR-KEYFIX
                    WHEN "blob" WHEN "len"
                       MOVE 1 TO JR-KEY-ALLOWED-OK
                 END-EVALUATE
              WHEN 36
                 EVALUATE JR-KEYFIX
                    WHEN "after" WHEN "tokens"
                       MOVE 1 TO JR-KEY-ALLOWED-OK
                 END-EVALUATE
              WHEN 37
                 EVALUATE JR-KEYFIX
                    WHEN "arguments" WHEN "name"
                       MOVE 1 TO JR-KEY-ALLOWED-OK
                 END-EVALUATE
              WHEN 38
                 EVALUATE JR-KEYFIX
                    WHEN "name" WHEN "service" WHEN "url" WHEN "mode"
                    WHEN "credential_file" WHEN "price_usd"
                    WHEN "checked_on"
                       MOVE 1 TO JR-KEY-ALLOWED-OK
                 END-EVALUATE
              WHEN 39
                 EVALUATE JR-KEYFIX
                    WHEN "name" WHEN "kind" WHEN "data"
                       MOVE 1 TO JR-KEY-ALLOWED-OK
                 END-EVALUATE
           END-EVALUATE
           EXIT.

       JR-LOOKUP-KEY.
           CALL "JSON-FIND" USING JR-NODE JR-KEY JR-KEYLEN JR-CHILD
           EXIT.

       JR-FIELD.
           MOVE 0 TO JR-VFAIL
           MOVE SPACES TO JR-VMSG
           PERFORM JR-LOOKUP-KEY
           IF JR-CHILD = 0
              IF JR-REQ = 1
                 MOVE SPACES TO JR-VMSG
                 STRING "missing field `"
                   JR-KEY(1:JR-KEYLEN) "`"
                   DELIMITED BY SIZE INTO JR-VMSG
                 END-STRING
                 MOVE 1 TO JR-VFAIL
              END-IF
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING JR-CHILD JR-TYPE
           EVALUATE JR-EXPECT
              WHEN 1
                 IF JR-TYPE NOT = 1
                    PERFORM JR-FIELD-TYPE-ERROR
                 END-IF
              WHEN 2
                 IF JR-TYPE NOT = 2
                    PERFORM JR-FIELD-TYPE-ERROR
                 END-IF
              WHEN 3
                 IF JR-TYPE NOT = 3
                    PERFORM JR-FIELD-TYPE-ERROR
                 ELSE
                    CALL "JSON-GET-STRING" USING JR-CHILD JR-STR
                      JR-STRMAX JR-STRLEN JR-JERR
                    IF FUNCTION TRIM(JR-JERR) NOT = SPACES
                       PERFORM JR-FIELD-TYPE-ERROR
                    END-IF
                 END-IF
              WHEN 4
                 IF JR-TYPE NOT = 4
                    PERFORM JR-FIELD-TYPE-ERROR
                 ELSE
                    CALL "JSON-GET-INT" USING JR-CHILD JR-VAL JR-OK
                    IF JR-OK NOT = 1 OR JR-VAL < 0
                       PERFORM JR-FIELD-TYPE-ERROR
                    END-IF
                 END-IF
              WHEN 5
                 IF JR-TYPE NOT = 5 AND JR-TYPE NOT = 6
                    PERFORM JR-FIELD-TYPE-ERROR
                 END-IF
              WHEN 6
                 IF JR-TYPE NOT = 3 AND JR-TYPE NOT = 7
                    PERFORM JR-FIELD-TYPE-ERROR
                 ELSE IF JR-TYPE = 3
                    CALL "JSON-GET-STRING" USING JR-CHILD JR-STR
                      JR-STRMAX JR-STRLEN JR-JERR
                    IF FUNCTION TRIM(JR-JERR) NOT = SPACES
                       PERFORM JR-FIELD-TYPE-ERROR
                    END-IF
                 END-IF
              WHEN 7
                 IF JR-TYPE NOT = 4 AND JR-TYPE NOT = 7
                    PERFORM JR-FIELD-TYPE-ERROR
                 ELSE IF JR-TYPE = 4
                    CALL "JSON-GET-INT" USING JR-CHILD JR-VAL JR-OK
                    IF JR-OK NOT = 1 OR JR-VAL < 0
                       PERFORM JR-FIELD-TYPE-ERROR
                    END-IF
                 END-IF
              WHEN 8
                 IF JR-TYPE NOT = 1 AND JR-TYPE NOT = 7
                    PERFORM JR-FIELD-TYPE-ERROR
                 END-IF
              WHEN 9
                 IF JR-TYPE NOT = 2
                    PERFORM JR-FIELD-TYPE-ERROR
                 ELSE
                    PERFORM JR-CHECK-STRING-ARRAY
                 END-IF
              WHEN 10
                 PERFORM JR-CHECK-PICO
              WHEN 13
                 IF JR-TYPE = 7
                    CONTINUE
                 ELSE
                    PERFORM JR-CHECK-PICO
                 END-IF
              WHEN 11
                 CONTINUE
           END-EVALUATE
           EXIT.

       JR-FIELD-TYPE-ERROR.
           MOVE SPACES TO JR-VMSG
           STRING "field `" JR-KEY(1:JR-KEYLEN) "`: wrong type"
             DELIMITED BY SIZE INTO JR-VMSG
           END-STRING
           MOVE 1 TO JR-VFAIL
           EXIT.

       JR-CHECK-STRING-ARRAY.
           CALL "JSON-ARRAY-COUNT" USING JR-CHILD JR-ARRAY-CNT
           PERFORM VARYING JR-ARRAY-IDX FROM 1 BY 1
              UNTIL JR-ARRAY-IDX > JR-ARRAY-CNT
              CALL "JSON-ARRAY-AT" USING JR-CHILD JR-ARRAY-IDX
                JR-ARRAY-ITEM
              CALL "JSON-TYPE" USING JR-ARRAY-ITEM JR-TYPE
              IF JR-TYPE NOT = 3
                 PERFORM JR-FIELD-TYPE-ERROR
                 EXIT PARAGRAPH
              END-IF
           END-PERFORM
           EXIT.

       JR-CHECK-PICO.
           CALL "JSON-TYPE" USING JR-CHILD JR-TYPE
           IF JR-TYPE = 4
              CALL "JSON-GET-INT" USING JR-CHILD JR-VAL JR-OK
              IF JR-OK NOT = 1 OR JR-VAL < 0
                 PERFORM JR-FIELD-TYPE-ERROR
              END-IF
              EXIT PARAGRAPH
           END-IF
           IF JR-TYPE = 3
              CALL "JSON-GET-STRING" USING JR-CHILD JR-STR
                JR-STRMAX JR-STRLEN JR-JERR
              IF FUNCTION TRIM(JR-JERR) NOT = SPACES OR
                 JR-STRLEN < 1
                 PERFORM JR-FIELD-TYPE-ERROR
                 EXIT PARAGRAPH
              END-IF
              PERFORM JR-CHECK-DIGITS-STR
              IF JR-STR-DIGITS-OK NOT = 1
                 PERFORM JR-FIELD-TYPE-ERROR
              END-IF
              EXIT PARAGRAPH
           END-IF
           PERFORM JR-FIELD-TYPE-ERROR
           EXIT.

       JR-CHECK-DIGITS-STR.
           MOVE 1 TO JR-STR-DIGITS-OK
           PERFORM VARYING JR-I FROM 1 BY 1 UNTIL JR-I > JR-STRLEN
              MOVE JR-STR(JR-I:1) TO JR-CH
              MOVE FUNCTION ORD(JR-CH) TO JR-ORD
              SUBTRACT 1 FROM JR-ORD
              IF JR-ORD < 48 OR JR-ORD > 57
                 MOVE 0 TO JR-STR-DIGITS-OK
                 EXIT PERFORM
              END-IF
           END-PERFORM
           EXIT.

       JR-GET-ENUM.
           MOVE SPACES TO JR-ENUM-NAME
           MOVE 0 TO JR-ENUM-LEN
           MOVE 0 TO JR-VFAIL
           MOVE SPACES TO JR-VMSG
           PERFORM JR-LOOKUP-KEY
           IF JR-CHILD = 0
              MOVE SPACES TO JR-VMSG
              STRING "missing field `" JR-KEY(1:JR-KEYLEN) "`"
                DELIMITED BY SIZE INTO JR-VMSG
              END-STRING
              MOVE 1 TO JR-VFAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING JR-CHILD JR-TYPE
           IF JR-TYPE NOT = 3
              PERFORM JR-FIELD-TYPE-ERROR
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-GET-STRING" USING JR-CHILD JR-STR
             JR-STRMAX JR-STRLEN JR-JERR
           IF FUNCTION TRIM(JR-JERR) NOT = SPACES
              PERFORM JR-FIELD-TYPE-ERROR
              EXIT PARAGRAPH
           END-IF
           IF JR-STRLEN > 128
              PERFORM JR-FIELD-TYPE-ERROR
              EXIT PARAGRAPH
           END-IF
           MOVE JR-STR(1:JR-STRLEN) TO JR-ENUM-NAME
           MOVE JR-STRLEN TO JR-ENUM-LEN
           EXIT.

       JR-VALIDATE-KIND.
           MOVE 0 TO JR-VFAIL
           MOVE SPACES TO JR-VMSG
           EVALUATE JR-KIND
              WHEN 1
                 PERFORM JR-VALIDATE-OPEN
              WHEN 2
                 PERFORM JR-VALIDATE-TERMS
              WHEN 3
                 PERFORM JR-VALIDATE-SAY
              WHEN 4
                 PERFORM JR-VALIDATE-INTENT
              WHEN 5
                 PERFORM JR-VALIDATE-RECEIPT
              WHEN 6
                 PERFORM JR-VALIDATE-NOTCOPIED
              WHEN 7
                 PERFORM JR-VALIDATE-CHANGED
              WHEN 8
                 PERFORM JR-VALIDATE-PAGE
              WHEN 9
                 PERFORM JR-VALIDATE-SEARCH
              WHEN 10
                 PERFORM JR-VALIDATE-UNDONE
              WHEN 11
                 PERFORM JR-VALIDATE-SHORTENED
              WHEN 12
                 PERFORM JR-VALIDATE-END
              WHEN 13
                 PERFORM JR-VALIDATE-ASK
              WHEN 14
                 PERFORM JR-VALIDATE-ANSWER
              WHEN 15
                 PERFORM JR-VALIDATE-WITHDRAW
           END-EVALUATE
           EXIT.

       JR-SET-KEY.
           EXIT.

       JR-VALIDATE-OPEN.
           MOVE "thread" TO JR-KEY MOVE 6 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "renderer" TO JR-KEY MOVE 8 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 4 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "unix_ms" TO JR-KEY MOVE 7 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 4 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "role" TO JR-KEY MOVE 4 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 6 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "version" TO JR-KEY MOVE 7 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 6 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "forked_from" TO JR-KEY MOVE 11 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 8 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           EXIT.

       JR-VALIDATE-TERMS.
           MOVE "folder" TO JR-KEY MOVE 6 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "system" TO JR-KEY MOVE 6 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 6 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "tool_guidance" TO JR-KEY MOVE 13 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 6 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "reads" TO JR-KEY MOVE 5 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 9 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "writes" TO JR-KEY MOVE 6 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 9 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "web" TO JR-KEY MOVE 3 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 5 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "delegation_pinned" TO JR-KEY MOVE 17 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 5 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "delegation" TO JR-KEY MOVE 10 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 6 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "mcp" TO JR-KEY MOVE 3 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 9 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "tools" TO JR-KEY MOVE 5 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 9 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "view_notice" TO JR-KEY MOVE 11 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 6 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "search" TO JR-KEY MOVE 6 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 8 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "origin" TO JR-KEY MOVE 6 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 8 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "route" TO JR-KEY MOVE 5 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 1 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE JR-CHILD TO JR-SAVE1
           MOVE 20 TO JR-KIND-CHK
           MOVE JR-CHILD TO JR-NODE
           PERFORM JR-CHECK-OBJECT-KEYS
           MOVE JR-SAVE1 TO JR-NODE
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "name" TO JR-KEY MOVE 4 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "base_url" TO JR-KEY MOVE 8 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "model" TO JR-KEY MOVE 5 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "billing" TO JR-KEY MOVE 7 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "providers" TO JR-KEY MOVE 9 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 9 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "effort" TO JR-KEY MOVE 6 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 6 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "effort_pinned" TO JR-KEY MOVE 13 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 5 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "tier" TO JR-KEY MOVE 4 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 6 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "key_file" TO JR-KEY MOVE 8 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 6 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "only_from" TO JR-KEY MOVE 9 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 6 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "only_as" TO JR-KEY MOVE 7 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 6 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "settings" TO JR-KEY MOVE 8 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 8 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "billing" TO JR-KEY MOVE 7 TO JR-KEYLEN
           PERFORM JR-LOOKUP-KEY
           IF JR-CHILD > 0
              CALL "JSON-GET-STRING" USING JR-CHILD JR-STR
                JR-STRMAX JR-STRLEN JR-JERR
              IF JR-STR(1:JR-STRLEN) NOT = "metered" AND
                 JR-STR(1:JR-STRLEN) NOT = "subscription" AND
                 JR-STR(1:JR-STRLEN) NOT = "local"
                 MOVE "field `billing`: unknown value" TO JR-VMSG
                 MOVE 1 TO JR-VFAIL
                 EXIT PARAGRAPH
              END-IF
           END-IF
           EXIT.

       JR-VALIDATE-SAY.
           MOVE "text" TO JR-KEY MOVE 4 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "by" TO JR-KEY MOVE 2 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 6 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "piped" TO JR-KEY MOVE 5 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 6 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "pictures" TO JR-KEY MOVE 8 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 2 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "note" TO JR-KEY MOVE 4 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 6 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "with" TO JR-KEY MOVE 4 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 9 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "offers" TO JR-KEY MOVE 6 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 9 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "after" TO JR-KEY MOVE 5 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 7 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           EXIT.

       JR-VALIDATE-INTENT.
           MOVE "id" TO JR-KEY MOVE 2 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "effect" TO JR-KEY MOVE 6 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 1 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE JR-CHILD TO JR-CHILD2
           MOVE JR-CHILD TO JR-NODE
           MOVE "effect" TO JR-KEY MOVE 6 TO JR-KEYLEN
           PERFORM JR-GET-ENUM
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE JR-ENUM-NAME(1:JR-ENUM-LEN) TO JR-EFFECT-NAME
           MOVE JR-ENUM-LEN TO JR-EFFECT-NAMELEN
           EVALUATE JR-EFFECT-NAME(1:JR-EFFECT-NAMELEN)
              WHEN "model"
                 MOVE 21 TO JR-KIND-CHK
                 PERFORM JR-CHECK-OBJECT-KEYS
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "base_url" TO JR-KEY MOVE 8 TO JR-KEYLEN
                 MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "params" TO JR-KEY MOVE 6 TO JR-KEYLEN
                 MOVE 1 TO JR-REQ MOVE 1 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "request_sha256" TO JR-KEY MOVE 14 TO JR-KEYLEN
                 MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "reserved" TO JR-KEY MOVE 8 TO JR-KEYLEN
                 MOVE 1 TO JR-REQ MOVE 10 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "api" TO JR-KEY MOVE 3 TO JR-KEYLEN
                 MOVE 0 TO JR-REQ MOVE 6 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "billing" TO JR-KEY MOVE 7 TO JR-KEYLEN
                 MOVE 0 TO JR-REQ MOVE 6 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "system" TO JR-KEY MOVE 6 TO JR-KEYLEN
                 MOVE 0 TO JR-REQ MOVE 6 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "price" TO JR-KEY MOVE 5 TO JR-KEYLEN
                 MOVE 0 TO JR-REQ MOVE 8 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
              WHEN "tool"
                 MOVE 22 TO JR-KIND-CHK
                 PERFORM JR-CHECK-OBJECT-KEYS
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "id" TO JR-KEY MOVE 2 TO JR-KEYLEN
                 MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "type" TO JR-KEY MOVE 4 TO JR-KEYLEN
                 MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "function" TO JR-KEY MOVE 8 TO JR-KEYLEN
                 MOVE 1 TO JR-REQ MOVE 1 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE JR-CHILD TO JR-SAVE1
                 MOVE 37 TO JR-KIND-CHK
                 MOVE JR-CHILD TO JR-NODE
                 PERFORM JR-CHECK-OBJECT-KEYS
                 MOVE JR-SAVE1 TO JR-NODE
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "arguments" TO JR-KEY MOVE 9 TO JR-KEYLEN
                 MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "name" TO JR-KEY MOVE 4 TO JR-KEYLEN
                 MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
              WHEN "search"
                 MOVE 23 TO JR-KIND-CHK
                 PERFORM JR-CHECK-OBJECT-KEYS
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "by" TO JR-KEY MOVE 2 TO JR-KEYLEN
                 MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "url" TO JR-KEY MOVE 3 TO JR-KEYLEN
                 MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "body" TO JR-KEY MOVE 4 TO JR-KEYLEN
                 MOVE 1 TO JR-REQ MOVE 1 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "price_usd" TO JR-KEY MOVE 9 TO JR-KEYLEN
                 MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
              WHEN "renewal"
                 MOVE 24 TO JR-KIND-CHK
                 PERFORM JR-CHECK-OBJECT-KEYS
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "url" TO JR-KEY MOVE 3 TO JR-KEYLEN
                 MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
              WHEN OTHER
                 MOVE "unknown effect" TO JR-VMSG
                 MOVE 1 TO JR-VFAIL
           END-EVALUATE
           MOVE JR-ROOT-NODE TO JR-NODE
           EXIT.

       JR-VALIDATE-RECEIPT.
           MOVE "id" TO JR-KEY MOVE 2 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "duration_ms" TO JR-KEY MOVE 11 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 4 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "outcome" TO JR-KEY MOVE 7 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 1 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE JR-CHILD TO JR-CHILD2
           MOVE JR-CHILD TO JR-NODE
           MOVE "outcome" TO JR-KEY MOVE 7 TO JR-KEYLEN
           PERFORM JR-GET-ENUM
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE JR-ENUM-NAME(1:JR-ENUM-LEN) TO JR-OUTCOME-NAME
           MOVE JR-ENUM-LEN TO JR-OUTCOME-NAMELEN
           EVALUATE JR-OUTCOME-NAME(1:JR-OUTCOME-NAMELEN)
              WHEN "model"
                 MOVE 25 TO JR-KIND-CHK
                 PERFORM JR-CHECK-OBJECT-KEYS
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "status" TO JR-KEY MOVE 6 TO JR-KEYLEN
                 PERFORM JR-GET-ENUM
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "billing" TO JR-KEY MOVE 7 TO JR-KEYLEN
                 MOVE 1 TO JR-REQ MOVE 1 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE JR-CHILD2 TO JR-SAVE1
                 PERFORM JR-VALIDATE-BILLING
                 MOVE JR-SAVE1 TO JR-NODE
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "text" TO JR-KEY MOVE 4 TO JR-KEYLEN
                 MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "tool_calls" TO JR-KEY MOVE 10 TO JR-KEYLEN
                 MOVE 1 TO JR-REQ MOVE 2 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 PERFORM JR-VALIDATE-TOOLCALLS
                 MOVE JR-CHILD2 TO JR-NODE
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "raw" TO JR-KEY MOVE 3 TO JR-KEYLEN
                 MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "http_status" TO JR-KEY MOVE 11 TO JR-KEYLEN
                 MOVE 0 TO JR-REQ MOVE 7 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "response_provider" TO JR-KEY
                 MOVE 17 TO JR-KEYLEN
                 MOVE 0 TO JR-REQ MOVE 6 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "response_model" TO JR-KEY
                 MOVE 14 TO JR-KEYLEN
                 MOVE 0 TO JR-REQ MOVE 6 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "response_effort" TO JR-KEY
                 MOVE 15 TO JR-KEYLEN
                 MOVE 0 TO JR-REQ MOVE 6 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "response_tier" TO JR-KEY
                 MOVE 13 TO JR-KEYLEN
                 MOVE 0 TO JR-REQ MOVE 6 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "response_id" TO JR-KEY MOVE 11 TO JR-KEYLEN
                 MOVE 0 TO JR-REQ MOVE 6 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "prompt_tokens" TO JR-KEY MOVE 13 TO JR-KEYLEN
                 MOVE 0 TO JR-REQ MOVE 7 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "cached_tokens" TO JR-KEY MOVE 13 TO JR-KEYLEN
                 MOVE 0 TO JR-REQ MOVE 7 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "cache_write_tokens" TO JR-KEY
                 MOVE 18 TO JR-KEYLEN
                 MOVE 0 TO JR-REQ MOVE 7 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "completion_tokens" TO JR-KEY
                 MOVE 17 TO JR-KEYLEN
                 MOVE 0 TO JR-REQ MOVE 7 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "reasoning_tokens" TO JR-KEY
                 MOVE 16 TO JR-KEYLEN
                 MOVE 0 TO JR-REQ MOVE 7 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "items" TO JR-KEY MOVE 5 TO JR-KEYLEN
                 MOVE 0 TO JR-REQ MOVE 2 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "request_id" TO JR-KEY MOVE 10 TO JR-KEYLEN
                 MOVE 0 TO JR-REQ MOVE 6 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "again_in" TO JR-KEY MOVE 8 TO JR-KEYLEN
                 MOVE 0 TO JR-REQ MOVE 7 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "error" TO JR-KEY MOVE 5 TO JR-KEYLEN
                 MOVE 0 TO JR-REQ MOVE 6 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
              WHEN "tool"
                 MOVE 27 TO JR-KIND-CHK
                 PERFORM JR-CHECK-OBJECT-KEYS
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "ran" TO JR-KEY MOVE 3 TO JR-KEYLEN
                 MOVE 1 TO JR-REQ MOVE 5 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "content" TO JR-KEY MOVE 7 TO JR-KEYLEN
                 MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "error" TO JR-KEY MOVE 5 TO JR-KEYLEN
                 MOVE 0 TO JR-REQ MOVE 6 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "used" TO JR-KEY MOVE 4 TO JR-KEYLEN
                 MOVE 0 TO JR-REQ MOVE 8 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 IF JR-CHILD > 0
                    CALL "JSON-TYPE" USING JR-CHILD JR-TYPE
                    IF JR-TYPE = 1
                       MOVE JR-CHILD TO JR-SAVE1
                       MOVE 28 TO JR-KIND-CHK
                       MOVE JR-CHILD TO JR-NODE
                       PERFORM JR-CHECK-OBJECT-KEYS
                       MOVE JR-SAVE1 TO JR-NODE
                       IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                       MOVE "user_us" TO JR-KEY MOVE 7 TO JR-KEYLEN
                       MOVE 1 TO JR-REQ MOVE 4 TO JR-EXPECT
                       PERFORM JR-FIELD
                       IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                       MOVE "system_us" TO JR-KEY MOVE 9 TO JR-KEYLEN
                       MOVE 1 TO JR-REQ MOVE 4 TO JR-EXPECT
                       PERFORM JR-FIELD
                       IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                       MOVE "peak_rss_bytes" TO JR-KEY
                       MOVE 14 TO JR-KEYLEN
                       MOVE 0 TO JR-REQ MOVE 7 TO JR-EXPECT
                       PERFORM JR-FIELD
                       IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                    END-IF
                 END-IF
              WHEN "search"
                 MOVE 29 TO JR-KIND-CHK
                 PERFORM JR-CHECK-OBJECT-KEYS
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "sent" TO JR-KEY MOVE 4 TO JR-KEYLEN
                 MOVE 1 TO JR-REQ MOVE 5 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "http_status" TO JR-KEY MOVE 11 TO JR-KEYLEN
                 MOVE 0 TO JR-REQ MOVE 7 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "search" TO JR-KEY MOVE 6 TO JR-KEYLEN
                 MOVE 0 TO JR-REQ MOVE 6 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "counted" TO JR-KEY MOVE 7 TO JR-KEYLEN
                 MOVE 0 TO JR-REQ MOVE 11 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "error" TO JR-KEY MOVE 5 TO JR-KEYLEN
                 MOVE 0 TO JR-REQ MOVE 6 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
              WHEN "renewal"
                 MOVE 30 TO JR-KIND-CHK
                 PERFORM JR-CHECK-OBJECT-KEYS
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "sent" TO JR-KEY MOVE 4 TO JR-KEYLEN
                 MOVE 1 TO JR-REQ MOVE 5 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
                 MOVE "error" TO JR-KEY MOVE 5 TO JR-KEYLEN
                 MOVE 0 TO JR-REQ MOVE 6 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
              WHEN OTHER
                 MOVE "unknown outcome" TO JR-VMSG
                 MOVE 1 TO JR-VFAIL
           END-EVALUATE
           MOVE JR-ROOT-NODE TO JR-NODE
           EXIT.

       JR-VALIDATE-BILLING.
           MOVE JR-CHILD TO JR-SAVE2
           MOVE 26 TO JR-KIND-CHK
           MOVE JR-CHILD TO JR-NODE
           PERFORM JR-CHECK-OBJECT-KEYS
           IF JR-VFAIL = 1
              MOVE JR-SAVE2 TO JR-NODE
              EXIT PARAGRAPH
           END-IF
           MOVE "status" TO JR-KEY MOVE 6 TO JR-KEYLEN
           PERFORM JR-GET-ENUM
           IF JR-VFAIL = 1
              MOVE JR-SAVE2 TO JR-NODE
              EXIT PARAGRAPH
           END-IF
           MOVE JR-ENUM-NAME(1:JR-ENUM-LEN) TO JR-STATUS-NAME
           MOVE JR-ENUM-LEN TO JR-STATUS-NAMELEN
           EVALUATE JR-STATUS-NAME(1:JR-STATUS-NAMELEN)
              WHEN "verified_zero"
                 MOVE "reason" TO JR-KEY MOVE 6 TO JR-KEYLEN
                 MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT
                 PERFORM JR-FIELD
              WHEN "not_metered"
                 CONTINUE
              WHEN "settled"
                 MOVE "cost_picos" TO JR-KEY MOVE 10 TO JR-KEYLEN
                 MOVE 1 TO JR-REQ MOVE 10 TO JR-EXPECT
                 PERFORM JR-FIELD
              WHEN "unknown"
                 MOVE "reason" TO JR-KEY MOVE 6 TO JR-KEYLEN
                 MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT
                 PERFORM JR-FIELD
                 IF JR-VFAIL = 0
                    MOVE "reported_cost_picos" TO JR-KEY
                    MOVE 19 TO JR-KEYLEN
                    MOVE 0 TO JR-REQ MOVE 13 TO JR-EXPECT
                    PERFORM JR-FIELD
                 END-IF
              WHEN OTHER
                 MOVE "unknown billing status" TO JR-VMSG
                 MOVE 1 TO JR-VFAIL
           END-EVALUATE
           MOVE JR-SAVE2 TO JR-NODE
           EXIT.

       JR-VALIDATE-TOOLCALLS.
           MOVE "tool_calls" TO JR-KEY MOVE 10 TO JR-KEYLEN
           PERFORM JR-LOOKUP-KEY
           IF JR-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-ARRAY-COUNT" USING JR-CHILD JR-ARRAY-CNT
           MOVE JR-CHILD TO JR-SAVE1
           PERFORM VARYING JR-ARRAY-IDX FROM 1 BY 1
              UNTIL JR-ARRAY-IDX > JR-ARRAY-CNT
              CALL "JSON-ARRAY-AT" USING JR-SAVE1 JR-ARRAY-IDX
                JR-ARRAY-ITEM
              CALL "JSON-TYPE" USING JR-ARRAY-ITEM JR-TYPE
              IF JR-TYPE NOT = 1
                 MOVE "field `tool_calls`: wrong type" TO JR-VMSG
                 MOVE 1 TO JR-VFAIL
                 EXIT PARAGRAPH
              END-IF
              MOVE 22 TO JR-KIND-CHK
              MOVE JR-ARRAY-ITEM TO JR-NODE
              PERFORM JR-CHECK-OBJECT-KEYS
              IF JR-VFAIL = 1
                 EXIT PARAGRAPH
              END-IF
              MOVE "id" TO JR-KEY MOVE 2 TO JR-KEYLEN
              MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT
              PERFORM JR-FIELD
              IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
              MOVE "type" TO JR-KEY MOVE 4 TO JR-KEYLEN
              MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT
              PERFORM JR-FIELD
              IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
              MOVE "function" TO JR-KEY MOVE 8 TO JR-KEYLEN
              MOVE 1 TO JR-REQ MOVE 1 TO JR-EXPECT
              PERFORM JR-FIELD
              IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
              MOVE JR-CHILD TO JR-SAVE2
              MOVE 37 TO JR-KIND-CHK
              MOVE JR-CHILD TO JR-NODE
              PERFORM JR-CHECK-OBJECT-KEYS
              MOVE JR-SAVE2 TO JR-NODE
              IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
              MOVE "arguments" TO JR-KEY MOVE 9 TO JR-KEYLEN
              MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT
              PERFORM JR-FIELD
              IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
              MOVE "name" TO JR-KEY MOVE 4 TO JR-KEYLEN
              MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT
              PERFORM JR-FIELD
              IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           END-PERFORM
           MOVE JR-SAVE1 TO JR-CHILD
           MOVE JR-SAVE1 TO JR-NODE
           EXIT.

       JR-VALIDATE-NOTCOPIED.
           MOVE "files" TO JR-KEY MOVE 5 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 4 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "bytes" TO JR-KEY MOVE 5 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 4 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           EXIT.

       JR-VALIDATE-CHANGED.
           MOVE "id" TO JR-KEY MOVE 2 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "files" TO JR-KEY MOVE 5 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 2 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "doubt" TO JR-KEY MOVE 5 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 6 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "ignored" TO JR-KEY MOVE 7 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 9 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "lost" TO JR-KEY MOVE 4 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 9 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           EXIT.

       JR-VALIDATE-PAGE.
           MOVE "id" TO JR-KEY MOVE 2 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "number" TO JR-KEY MOVE 6 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 4 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "way" TO JR-KEY MOVE 3 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 9 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "read_at" TO JR-KEY MOVE 7 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 4 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "sha256" TO JR-KEY MOVE 6 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "bytes" TO JR-KEY MOVE 5 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 4 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "text" TO JR-KEY MOVE 4 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "shared" TO JR-KEY MOVE 6 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 5 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "hidden" TO JR-KEY MOVE 6 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 4 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "dated" TO JR-KEY MOVE 5 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 6 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "title" TO JR-KEY MOVE 5 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 6 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "links" TO JR-KEY MOVE 5 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 9 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           EXIT.

       JR-VALIDATE-SEARCH.
           MOVE "id" TO JR-KEY MOVE 2 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "number" TO JR-KEY MOVE 6 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 4 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "by" TO JR-KEY MOVE 2 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "queries" TO JR-KEY MOVE 7 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 9 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "asked_at" TO JR-KEY MOVE 8 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 4 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "pages" TO JR-KEY MOVE 5 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 4 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "text" TO JR-KEY MOVE 4 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "goal" TO JR-KEY MOVE 4 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 6 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "shared" TO JR-KEY MOVE 6 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 5 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "links" TO JR-KEY MOVE 5 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 9 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           EXIT.

       JR-VALIDATE-UNDONE.
           MOVE "files" TO JR-KEY MOVE 5 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 9 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "asked" TO JR-KEY MOVE 5 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "commands" TO JR-KEY MOVE 8 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 9 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           EXIT.

       JR-VALIDATE-SHORTENED.
           MOVE "kept" TO JR-KEY MOVE 4 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 8 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           IF JR-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING JR-CHILD JR-TYPE
           IF JR-TYPE = 7
              EXIT PARAGRAPH
           END-IF
           MOVE JR-CHILD TO JR-SAVE1
           MOVE 36 TO JR-KIND-CHK
           MOVE JR-CHILD TO JR-NODE
           PERFORM JR-CHECK-OBJECT-KEYS
           MOVE JR-SAVE1 TO JR-NODE
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "after" TO JR-KEY MOVE 5 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 4 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "tokens" TO JR-KEY MOVE 6 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 4 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           EXIT.

       JR-VALIDATE-END.
           MOVE "why" TO JR-KEY MOVE 3 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "detail" TO JR-KEY MOVE 6 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "why" TO JR-KEY MOVE 3 TO JR-KEYLEN
           PERFORM JR-LOOKUP-KEY
           CALL "JSON-GET-STRING" USING JR-CHILD JR-STR
             JR-STRMAX JR-STRLEN JR-JERR
           IF JR-STR(1:JR-STRLEN) NOT = "stopped" AND
              JR-STR(1:JR-STRLEN) NOT = "limit" AND
              JR-STR(1:JR-STRLEN) NOT = "failed"
              MOVE "field `why`: unknown value" TO JR-VMSG
              MOVE 1 TO JR-VFAIL
              EXIT PARAGRAPH
           END-IF
           EXIT.

       JR-VALIDATE-ASK.
           MOVE "id" TO JR-KEY MOVE 2 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "ask_kind" TO JR-KEY MOVE 8 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "title" TO JR-KEY MOVE 5 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "waits" TO JR-KEY MOVE 5 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "facts" TO JR-KEY MOVE 5 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 2 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "choices" TO JR-KEY MOVE 7 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 2 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "tool_intent_id" TO JR-KEY MOVE 14 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 6 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "ask_kind" TO JR-KEY MOVE 8 TO JR-KEYLEN
           PERFORM JR-LOOKUP-KEY
           CALL "JSON-GET-STRING" USING JR-CHILD JR-STR
             JR-STRMAX JR-STRLEN JR-JERR
           IF JR-STR(1:JR-STRLEN) NOT = "choice" AND
              JR-STR(1:JR-STRLEN) NOT = "permission"
              MOVE "field `ask_kind`: unknown value" TO JR-VMSG
              MOVE 1 TO JR-VFAIL
              EXIT PARAGRAPH
           END-IF
           EXIT.

       JR-VALIDATE-ANSWER.
           MOVE "id" TO JR-KEY MOVE 2 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "text" TO JR-KEY MOVE 4 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "choice" TO JR-KEY MOVE 6 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 7 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "granted" TO JR-KEY MOVE 7 TO JR-KEYLEN
           MOVE 0 TO JR-REQ MOVE 6 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           EXIT.

       JR-VALIDATE-WITHDRAW.
           MOVE "id" TO JR-KEY MOVE 2 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           MOVE "why" TO JR-KEY MOVE 3 TO JR-KEYLEN
           MOVE 1 TO JR-REQ MOVE 3 TO JR-EXPECT PERFORM JR-FIELD
           IF JR-VFAIL = 1 EXIT PARAGRAPH END-IF
           EXIT.

       JR-CHECK-THREAD.
           MOVE 0 TO JR-VFAIL
           MOVE SPACES TO JR-VMSG
           IF JR-COUNT = 0
              IF JR-KIND NOT = 1
                 MOVE "journal does not start with open" TO JR-VMSG
                 MOVE 1 TO JR-VFAIL
                 EXIT PARAGRAPH
              END-IF
           ELSE
              IF JR-KIND = 1
                 MOVE "second open record" TO JR-VMSG
                 MOVE 1 TO JR-VFAIL
                 EXIT PARAGRAPH
              END-IF
           END-IF
           EVALUATE JR-KIND
              WHEN 1
                 PERFORM JR-CHECK-OPEN
              WHEN 4
                 PERFORM JR-CHECK-INTENT
              WHEN 5
                 PERFORM JR-CHECK-RECEIPT
              WHEN 13
                 PERFORM JR-CHECK-ASK
              WHEN 14
                 PERFORM JR-CHECK-ANSWER
              WHEN 15
                 PERFORM JR-CHECK-WITHDRAW
           END-EVALUATE
           EXIT.

       JR-CHECK-OPEN.
           MOVE "thread" TO JR-KEY MOVE 6 TO JR-KEYLEN
           PERFORM JR-LOOKUP-KEY
           CALL "JSON-GET-STRING" USING JR-CHILD JR-STR
             JR-STRMAX JR-STRLEN JR-JERR
           IF JR-STRLEN = 0
              MOVE 1 TO JR-THREAD-EMPTY
           ELSE
              MOVE 0 TO JR-THREAD-EMPTY
              IF JR-STRLEN NOT = 32
                 MOVE "malformed thread id" TO JR-VMSG
                 MOVE 1 TO JR-VFAIL
                 EXIT PARAGRAPH
              END-IF
              PERFORM VARYING JR-I FROM 1 BY 1 UNTIL JR-I > 32
                 MOVE JR-STR(JR-I:1) TO JR-CH
                 MOVE FUNCTION ORD(JR-CH) TO JR-ORD
                 SUBTRACT 1 FROM JR-ORD
                 IF NOT ((JR-ORD >= 48 AND JR-ORD <= 57) OR
                    (JR-ORD >= 97 AND JR-ORD <= 102))
                    MOVE "malformed thread id" TO JR-VMSG
                    MOVE 1 TO JR-VFAIL
                    EXIT PARAGRAPH
                 END-IF
              END-PERFORM
           END-IF
           MOVE "renderer" TO JR-KEY MOVE 8 TO JR-KEYLEN
           PERFORM JR-LOOKUP-KEY
           CALL "JSON-GET-INT" USING JR-CHILD JR-VAL JR-OK
           IF JR-OK NOT = 1 OR JR-VAL NOT = 1
              MOVE SPACES TO JR-VMSG
              MOVE JR-VAL TO JR-FMT-VAL
              PERFORM JR-FMT
              STRING "unsupported renderer version "
                FUNCTION TRIM(JR-FMT-X)
                DELIMITED BY SIZE INTO JR-VMSG
              END-STRING
              MOVE 1 TO JR-VFAIL
              EXIT PARAGRAPH
           END-IF
           EXIT.

       JR-CHECK-INTENT.
           MOVE "id" TO JR-KEY MOVE 2 TO JR-KEYLEN
           PERFORM JR-LOOKUP-KEY
           CALL "JSON-GET-STRING" USING JR-CHILD JR-STR
             JR-STRMAX JR-STRLEN JR-JERR
           IF JR-STRLEN > 256
              MOVE "resource_limit: effect_id_length" TO JR-VMSG
              MOVE 1 TO JR-VFAIL
              EXIT PARAGRAPH
           END-IF
           MOVE JR-STR(1:JR-STRLEN) TO JR-TMPSTR(1:JR-STRLEN)
           MOVE JR-STRLEN TO JR-TMPSTRLEN
           PERFORM JR-EFFECT-HASH
           PERFORM JR-EFFECT-LOOKUP
           IF JR-E-FOUND = 1
              MOVE SPACES TO JR-VMSG
              STRING "duplicate effect id rejected: "
                JR-STR(1:JR-STRLEN)
                DELIMITED BY SIZE INTO JR-VMSG
              END-STRING
              MOVE 1 TO JR-VFAIL
              EXIT PARAGRAPH
           END-IF
           MOVE JR-HSLOT TO JR-E-HSLOT
           MOVE 1 TO JR-E-USED(JR-HSLOT)
           MOVE JR-STRLEN TO JR-E-IDLEN(JR-HSLOT)
           MOVE JR-STR(1:JR-STRLEN) TO JR-E-ID(JR-HSLOT)
           MOVE 0 TO JR-E-DONE(JR-HSLOT)
           PERFORM JR-EFFECT-TYPE
           MOVE JR-E-TYPE-VAL TO JR-E-TYPE(JR-HSLOT)
           EXIT.

       JR-EFFECT-HASH.
           MOVE 0 TO JR-HASH
           PERFORM VARYING JR-I FROM 1 BY 1 UNTIL JR-I > JR-TMPSTRLEN
              MOVE FUNCTION ORD(JR-TMPSTR(JR-I:1)) TO JR-ORD
              COMPUTE JR-HASH = FUNCTION MOD(
                 JR-HASH * 131 + JR-ORD, 16384)
           END-PERFORM
           COMPUTE JR-HSLOT = JR-HASH + 1
           EXIT.

       JR-EFFECT-LOOKUP.
           MOVE 0 TO JR-E-FOUND
           MOVE 0 TO JR-E-EMPTY
           PERFORM UNTIL JR-E-FOUND = 1 OR JR-E-EMPTY = 1
              IF JR-E-USED(JR-HSLOT) = 0
                 MOVE 1 TO JR-E-EMPTY
              ELSE IF JR-E-IDLEN(JR-HSLOT) = JR-TMPSTRLEN AND
                 JR-E-ID(JR-HSLOT)(1:JR-TMPSTRLEN) =
                 JR-TMPSTR(1:JR-TMPSTRLEN)
                 MOVE 1 TO JR-E-FOUND
              ELSE
                 ADD 1 TO JR-HSLOT
                 IF JR-HSLOT > 16384
                    MOVE 1 TO JR-HSLOT
                 END-IF
              END-IF
           END-PERFORM
           EXIT.

       JR-EFFECT-TYPE.
           MOVE 0 TO JR-E-TYPE-VAL
           MOVE "effect" TO JR-KEY MOVE 6 TO JR-KEYLEN
           PERFORM JR-LOOKUP-KEY
           CALL "JSON-GET-STRING" USING JR-CHILD JR-STR
             JR-STRMAX JR-STRLEN JR-JERR
           EVALUATE JR-STR(1:JR-STRLEN)
              WHEN "model" MOVE 1 TO JR-E-TYPE-VAL
              WHEN "tool" MOVE 2 TO JR-E-TYPE-VAL
              WHEN "search" MOVE 3 TO JR-E-TYPE-VAL
              WHEN "renewal" MOVE 4 TO JR-E-TYPE-VAL
           END-EVALUATE
           EXIT.

       JR-CHECK-RECEIPT.
           MOVE "id" TO JR-KEY MOVE 2 TO JR-KEYLEN
           PERFORM JR-LOOKUP-KEY
           CALL "JSON-GET-STRING" USING JR-CHILD JR-STR
             JR-STRMAX JR-STRLEN JR-JERR
           IF JR-STRLEN > 256
              MOVE "resource_limit: effect_id_length" TO JR-VMSG
              MOVE 1 TO JR-VFAIL
              EXIT PARAGRAPH
           END-IF
           MOVE JR-STR(1:JR-STRLEN) TO JR-TMPSTR(1:JR-STRLEN)
           MOVE JR-STRLEN TO JR-TMPSTRLEN
           PERFORM JR-EFFECT-HASH
           PERFORM JR-EFFECT-LOOKUP
           IF JR-E-FOUND NOT = 1 OR JR-E-DONE(JR-HSLOT) = 1
              MOVE SPACES TO JR-VMSG
              STRING "receipt without a matching open intent: "
                JR-STR(1:JR-STRLEN)
                DELIMITED BY SIZE INTO JR-VMSG
              END-STRING
              MOVE 1 TO JR-VFAIL
              EXIT PARAGRAPH
           END-IF
           MOVE "outcome" TO JR-KEY MOVE 7 TO JR-KEYLEN
           PERFORM JR-LOOKUP-KEY
           CALL "JSON-GET-STRING" USING JR-CHILD JR-STR
             JR-STRMAX JR-STRLEN JR-JERR
           MOVE 0 TO JR-OUT-TYPE
           EVALUATE JR-STR(1:JR-STRLEN)
              WHEN "model" MOVE 1 TO JR-OUT-TYPE
              WHEN "tool" MOVE 2 TO JR-OUT-TYPE
              WHEN "search" MOVE 3 TO JR-OUT-TYPE
              WHEN "renewal" MOVE 4 TO JR-OUT-TYPE
           END-EVALUATE
           IF JR-OUT-TYPE NOT = JR-E-TYPE(JR-HSLOT)
              MOVE SPACES TO JR-VMSG
              STRING "receipt without a matching open intent: "
                JR-TMPSTR(1:JR-TMPSTRLEN)
                DELIMITED BY SIZE INTO JR-VMSG
              END-STRING
              MOVE 1 TO JR-VFAIL
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO JR-E-DONE(JR-HSLOT)
           EXIT.

       JR-CHECK-ASK.
           MOVE "id" TO JR-KEY MOVE 2 TO JR-KEYLEN
           PERFORM JR-LOOKUP-KEY
           CALL "JSON-GET-STRING" USING JR-CHILD JR-STR
             JR-STRMAX JR-STRLEN JR-JERR
           IF JR-STRLEN > 256
              MOVE "resource_limit: ask_id_length" TO JR-VMSG
              MOVE 1 TO JR-VFAIL
              EXIT PARAGRAPH
           END-IF
           MOVE JR-STR(1:JR-STRLEN) TO JR-ASK-ID
           MOVE JR-STRLEN TO JR-ASK-IDLEN
           PERFORM JR-IS-BLANK
           IF JR-BLANK = 1
              MOVE "question id must not be empty" TO JR-VMSG
              MOVE 1 TO JR-VFAIL
              EXIT PARAGRAPH
           END-IF
           MOVE JR-ASK-ID(1:JR-ASK-IDLEN) TO JR-TMPSTR
           MOVE JR-ASK-IDLEN TO JR-TMPSTRLEN
           PERFORM JR-ASK-HASH
           PERFORM JR-ASK-LOOKUP
           IF JR-A-FOUND = 1
              MOVE "duplicate question id rejected" TO JR-VMSG
              MOVE 1 TO JR-VFAIL
              EXIT PARAGRAPH
           END-IF
           IF JR-ACTIVE = 1
              STRING "cannot open a second question while another is"
                " unanswered" DELIMITED BY SIZE INTO JR-VMSG
              END-STRING
              MOVE 1 TO JR-VFAIL
              EXIT PARAGRAPH
           END-IF
           MOVE "title" TO JR-KEY MOVE 5 TO JR-KEYLEN
           PERFORM JR-LOOKUP-KEY
           CALL "JSON-GET-STRING" USING JR-CHILD JR-STR
             JR-STRMAX JR-STRLEN JR-JERR
           IF JR-STRLEN > 1024
              MOVE "resource_limit: ask_title_length" TO JR-VMSG
              MOVE 1 TO JR-VFAIL
              EXIT PARAGRAPH
           END-IF
           MOVE JR-STR(1:JR-STRLEN) TO JR-ASK-TITLE
           MOVE JR-STRLEN TO JR-ASK-TITLELEN
           PERFORM JR-IS-BLANK-TITLE
           IF JR-BLANK = 1
              MOVE "question title must not be empty" TO JR-VMSG
              MOVE 1 TO JR-VFAIL
              EXIT PARAGRAPH
           END-IF
           MOVE "ask_kind" TO JR-KEY MOVE 8 TO JR-KEYLEN
           PERFORM JR-LOOKUP-KEY
           CALL "JSON-GET-STRING" USING JR-CHILD JR-STR
             JR-STRMAX JR-STRLEN JR-JERR
           MOVE 0 TO JR-ASK-KIND
           IF JR-STR(1:JR-STRLEN) = "choice"
              MOVE 1 TO JR-ASK-KIND
           END-IF
           IF JR-STR(1:JR-STRLEN) = "permission"
              MOVE 2 TO JR-ASK-KIND
           END-IF
           MOVE 0 TO JR-ASK-CHOICES
           MOVE "choices" TO JR-KEY MOVE 7 TO JR-KEYLEN
           PERFORM JR-LOOKUP-KEY
           IF JR-CHILD > 0
              CALL "JSON-TYPE" USING JR-CHILD JR-TYPE
              IF JR-TYPE = 2
                 CALL "JSON-ARRAY-COUNT" USING JR-CHILD JR-ASK-CHOICES
              END-IF
           END-IF
           IF JR-ASK-KIND = 2 AND JR-ASK-CHOICES = 0
              STRING "permission request must provide explicit"
                " numbered choices"
                DELIMITED BY SIZE INTO JR-VMSG
              END-STRING
              MOVE 1 TO JR-VFAIL
              EXIT PARAGRAPH
           END-IF
           MOVE JR-HSLOT TO JR-A-HSLOT
           MOVE 1 TO JR-A-USED(JR-A-HSLOT)
           MOVE JR-ASK-IDLEN TO JR-A-IDLEN(JR-A-HSLOT)
           MOVE JR-ASK-ID(1:JR-ASK-IDLEN) TO JR-A-ID(JR-A-HSLOT)
           MOVE 1 TO JR-ACTIVE
           MOVE JR-ASK-ID(1:JR-ASK-IDLEN) TO JR-ACT-ID(1:JR-ASK-IDLEN)
           MOVE JR-ASK-IDLEN TO JR-ACT-IDLEN
           MOVE JR-ASK-KIND TO JR-ACT-KIND
           MOVE JR-ASK-CHOICES TO JR-ACT-CHOICES
           MOVE JR-ASK-TITLE(1:JR-ASK-TITLELEN)
             TO JR-ACT-TITLE(1:JR-ASK-TITLELEN)
           EXIT.

       JR-ASK-HASH.
           MOVE 0 TO JR-HASH
           PERFORM VARYING JR-I FROM 1 BY 1 UNTIL JR-I > JR-TMPSTRLEN
              MOVE FUNCTION ORD(JR-TMPSTR(JR-I:1)) TO JR-ORD
              COMPUTE JR-HASH = FUNCTION MOD(
                 JR-HASH * 131 + JR-ORD, 2048)
           END-PERFORM
           COMPUTE JR-HSLOT = JR-HASH + 1
           EXIT.

       JR-ASK-LOOKUP.
           MOVE 0 TO JR-A-FOUND
           MOVE 0 TO JR-A-EMPTY
           PERFORM UNTIL JR-A-FOUND = 1 OR JR-A-EMPTY = 1
              IF JR-A-USED(JR-HSLOT) = 0
                 MOVE 1 TO JR-A-EMPTY
              ELSE IF JR-A-IDLEN(JR-HSLOT) = JR-TMPSTRLEN AND
                 JR-A-ID(JR-HSLOT)(1:JR-TMPSTRLEN) =
                 JR-TMPSTR(1:JR-TMPSTRLEN)
                 MOVE 1 TO JR-A-FOUND
              ELSE
                 ADD 1 TO JR-HSLOT
                 IF JR-HSLOT > 2048
                    MOVE 1 TO JR-HSLOT
                 END-IF
              END-IF
           END-PERFORM
           EXIT.

       JR-CHECK-ANSWER.
           MOVE "id" TO JR-KEY MOVE 2 TO JR-KEYLEN
           PERFORM JR-LOOKUP-KEY
           CALL "JSON-GET-STRING" USING JR-CHILD JR-STR
             JR-STRMAX JR-STRLEN JR-JERR
           IF JR-ACTIVE NOT = 1 OR
              JR-STRLEN NOT = JR-ACT-IDLEN OR
              JR-STR(1:JR-STRLEN) NOT = JR-ACT-ID(1:JR-ACT-IDLEN)
              STRING "stale_question: question does not match"
                " the open question"
                DELIMITED BY SIZE INTO JR-VMSG
              END-STRING
              MOVE 1 TO JR-VFAIL
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO JR-ASK-CHOICE-OK
           MOVE "choice" TO JR-KEY MOVE 6 TO JR-KEYLEN
           PERFORM JR-LOOKUP-KEY
           IF JR-CHILD > 0
              CALL "JSON-TYPE" USING JR-CHILD JR-TYPE
              IF JR-TYPE = 4
                 CALL "JSON-GET-INT" USING JR-CHILD JR-VAL JR-OK
                 IF JR-OK = 1
                    MOVE 1 TO JR-ASK-CHOICE-OK
                    MOVE JR-VAL TO JR-ASK-CHOICE-VAL
                 END-IF
              END-IF
           END-IF
           IF JR-ASK-CHOICE-OK = 1
              IF JR-ASK-CHOICE-VAL < 0 OR
                 JR-ASK-CHOICE-VAL >= JR-ACT-CHOICES
                 MOVE "invalid_choice: option does not exist" TO JR-VMSG
                 MOVE 1 TO JR-VFAIL
                 EXIT PARAGRAPH
              END-IF
           ELSE
              IF JR-ACT-KIND = 2
                 STRING "permission_requires_choice: permission"
                   " requests require an explicit numbered choice;"
                   " free text"
                   " cannot grant consent"
                   DELIMITED BY SIZE INTO JR-VMSG
                 END-STRING
                 MOVE 1 TO JR-VFAIL
                 EXIT PARAGRAPH
              END-IF
              MOVE "text" TO JR-KEY MOVE 4 TO JR-KEYLEN
              PERFORM JR-LOOKUP-KEY
              CALL "JSON-GET-STRING" USING JR-CHILD JR-STR
                JR-STRMAX JR-STRLEN JR-JERR
              PERFORM JR-IS-BLANK
              IF JR-BLANK = 1
                 STRING "empty_answer: provide a numbered choice or"
                   " non-empty text"
                   DELIMITED BY SIZE INTO JR-VMSG
                 END-STRING
                 MOVE 1 TO JR-VFAIL
                 EXIT PARAGRAPH
              END-IF
           END-IF
           MOVE 0 TO JR-ACTIVE
           EXIT.

       JR-CHECK-WITHDRAW.
           MOVE "id" TO JR-KEY MOVE 2 TO JR-KEYLEN
           PERFORM JR-LOOKUP-KEY
           CALL "JSON-GET-STRING" USING JR-CHILD JR-STR
             JR-STRMAX JR-STRLEN JR-JERR
           IF JR-ACTIVE NOT = 1 OR
              JR-STRLEN NOT = JR-ACT-IDLEN OR
              JR-STR(1:JR-STRLEN) NOT = JR-ACT-ID(1:JR-ACT-IDLEN)
              STRING "stale_question: question does not match"
                " the open question"
                DELIMITED BY SIZE INTO JR-VMSG
              END-STRING
              MOVE 1 TO JR-VFAIL
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO JR-ACTIVE
           EXIT.

       JR-IS-BLANK.
           MOVE 1 TO JR-BLANK
           PERFORM VARYING JR-I FROM 1 BY 1 UNTIL JR-I > JR-STRLEN
              MOVE JR-STR(JR-I:1) TO JR-CH
              IF JR-CH NOT = SPACE AND JR-CH NOT = X"09" AND
                 JR-CH NOT = X"0A" AND JR-CH NOT = X"0D"
                 MOVE 0 TO JR-BLANK
                 EXIT PERFORM
              END-IF
           END-PERFORM
           EXIT.

       JR-IS-BLANK-TITLE.
           MOVE 1 TO JR-BLANK
           PERFORM VARYING JR-I FROM 1 BY 1
              UNTIL JR-I > JR-ASK-TITLELEN
              MOVE JR-ASK-TITLE(JR-I:1) TO JR-CH
              IF JR-CH NOT = SPACE AND JR-CH NOT = X"09" AND
                 JR-CH NOT = X"0A" AND JR-CH NOT = X"0D"
                 MOVE 0 TO JR-BLANK
                 EXIT PERFORM
              END-IF
           END-PERFORM
           EXIT.

       END PROGRAM JOURNAL.
