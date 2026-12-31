       IDENTIFICATION DIVISION.
       PROGRAM-ID. HISTORY.
      * Render the conversation history as the compact JSON array of
      * OpenAI Chat messages produced by provider::chat::render for
      * PromptVersion::CURRENT (V3). Only Say and completed model
      * Receipt
      * records are rendered. Shortened records shorten older tool
      * output with the V3 notice. Terms, Intents, tool Receipts, End,
      * Undone, Ask/Answer/Withdraw, pictures, offers, reasoning items,
      * and delegate tool content are outside this experiment's scope
      * and are ignored or left unchanged.
      *
      * Explicit limits: journal input 4 MiB and 8192 records (enforced
      * by JOURNAL-READ); strings 1 MiB; built user content 3 MiB;
      * output 4 MiB (bounded by L-OUTMAX); escaped buffer 4 MiB; up to
      * 4096 tool calls per model receipt; 4 MiB decoded tool-call pool.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 HS-MAX-OUT PIC S9(9) COMP-5 VALUE 4194304.
       01 HS-MAX-STR PIC S9(9) COMP-5 VALUE 1048576.
       01 HS-MAX-CONTENT PIC S9(9) COMP-5 VALUE 3145728.
       01 HS-MAX-CALLS PIC S9(9) COMP-5 VALUE 4096.
       01 HS-MAX-POOL PIC S9(9) COMP-5 VALUE 4194304.
       01 HS-ESC-MAX PIC S9(9) COMP-5 VALUE 4194304.
       01 HS-FAIL PIC S9(4) COMP-5 VALUE 0.
       01 HS-ERR PIC X(512).
       01 HS-JERR PIC X(32).
       01 HS-JERRPOS PIC S9(9) COMP-5.
       01 HS-TAILCODE PIC S9(4) COMP-5.
       01 HS-TAILOFF PIC S9(18) COMP-5.
       01 HS-TAILDETAIL PIC X(512).
       01 HS-COUNT PIC S9(9) COMP-5.
       01 HS-IDX PIC S9(9) COMP-5.
       01 HS-KIND PIC S9(4) COMP-5.
       01 HS-LOAD-IDX PIC S9(9) COMP-5.
       01 HS-OUTLEN PIC S9(9) COMP-5.
       01 HS-NEED-COMMA PIC S9(4) COMP-5.
       01 HS-PAYLOAD PIC X(4194304).
       01 HS-PAYLOADLEN PIC S9(9) COMP-5.
       01 HS-PAYLOADMAX PIC S9(9) COMP-5 VALUE 4194304.
       01 HS-PLOADERR PIC X(512).
       01 HS-ROOT PIC S9(9) COMP-5.
       01 HS-NODE PIC S9(9) COMP-5.
       01 HS-CHILD PIC S9(9) COMP-5.
       01 HS-SAVE1 PIC S9(9) COMP-5.
       01 HS-TYPE PIC S9(9) COMP-5.
       01 HS-ITEM-NODE PIC S9(9) COMP-5.
       01 HS-OUTCOME-NODE PIC S9(9) COMP-5.
       01 HS-EFFECT-NODE PIC S9(9) COMP-5.
       01 HS-FUNC-NODE PIC S9(9) COMP-5.
       01 HS-CALLS-NODE PIC S9(9) COMP-5.
       01 HS-STR PIC X(1048576).
       01 HS-STRMAX PIC S9(9) COMP-5 VALUE 1048576.
       01 HS-STRLEN PIC S9(9) COMP-5.
       01 HS-CONTENT PIC X(3145728).
       01 HS-CONTENTLEN PIC S9(9) COMP-5.
       01 HS-ESC PIC X(4194304).
       01 HS-ESCLEN PIC S9(9) COMP-5.
       01 HS-LIT PIC X(256).
       01 HS-LITLEN PIC S9(9) COMP-5.
       01 HS-KEY PIC X(256).
       01 HS-KEYLEN PIC S9(9) COMP-5.
       01 HS-PRESENT PIC S9(4) COMP-5.
       01 HS-BY-LEAD PIC S9(4) COMP-5.
       01 HS-POS PIC S9(9) COMP-5.
       01 HS-SEG-START PIC S9(9) COMP-5.
       01 HS-SLICE-START PIC S9(9) COMP-5.
       01 HS-SLICE-LEN PIC S9(9) COMP-5.
       01 HS-SLICE-OFF PIC S9(9) COMP-5.
       01 HS-I PIC S9(9) COMP-5.
       01 HS-CH PIC X.
       01 HS-INTENT-ID PIC X(1048576).
       01 HS-INTENT-IDLEN PIC S9(9) COMP-5.
       01 HS-FOUND-INTENT PIC S9(4) COMP-5.
       01 HS-FOUND-CONTENT PIC S9(4) COMP-5.
       01 HS-SCAN-IDX PIC S9(9) COMP-5.
       01 HS-SCAN-KIND PIC S9(4) COMP-5.
       01 HS-SCAN-DONE PIC S9(4) COMP-5.
       01 HS-CALL-COUNT PIC S9(9) COMP-5.
       01 HS-CALL-IDX PIC S9(9) COMP-5.
       01 HS-CALL-POOL PIC X(4194304).
       01 HS-CALL-USED PIC S9(9) COMP-5.
       01 HS-POOL-OFF PIC S9(9) COMP-5.
       01 HS-POOL-LEN PIC S9(9) COMP-5.
       01 HS-CALLS.
          05 HS-CALL OCCURS 4096.
             10 HS-C-ID-OFF PIC S9(9) COMP-5.
             10 HS-C-ID-LEN PIC S9(9) COMP-5.
             10 HS-C-NAME-OFF PIC S9(9) COMP-5.
             10 HS-C-NAME-LEN PIC S9(9) COMP-5.
             10 HS-C-TYPE-OFF PIC S9(9) COMP-5.
             10 HS-C-TYPE-LEN PIC S9(9) COMP-5.
             10 HS-C-ARGS-OFF PIC S9(9) COMP-5.
             10 HS-C-ARGS-LEN PIC S9(9) COMP-5.
       01 HS-MATCH PIC S9(4) COMP-5.
       01 HS-CUR-ID-OFF PIC S9(9) COMP-5.
       01 HS-CUR-ID-LEN PIC S9(9) COMP-5.
       01 HS-CUR-NAME-OFF PIC S9(9) COMP-5.
       01 HS-CUR-NAME-LEN PIC S9(9) COMP-5.
       01 HS-LEAD-SEP PIC X(2) VALUE X"0A0A".
       01 HS-STDIN-OPEN PIC X(10)
          VALUE X"0A0A3C737464696E3E0A".
       01 HS-STDIN-CLOSE PIC X(9)
          VALUE X"0A3C2F737464696E3E".
       01 HS-ESCAPED-CLOSE PIC X(3) VALUE X"3C5C2F".
       01 HS-LAST-BUF PIC X(1048576).
       01 HS-LAST-LEN PIC S9(9) COMP-5.
       01 HS-LAST-USER PIC S9(4) COMP-5.
       01 HS-NL-ESC PIC X(4) VALUE X"5C6E5C6E".
       01 HS-SCAN-INTENT PIC S9(9) COMP-5.
       01 HS-INTENT-DONE PIC S9(4) COMP-5.
       01 HS-INTENT-KIND PIC S9(4) COMP-5.
       01 HS-SHORT-0 PIC S9(9) COMP-5.
       01 HS-SHORT-USER PIC S9(4) COMP-5.
       01 HS-SHORT-VAL PIC S9(18) COMP-5.
       01 HS-SHORT-OK PIC S9(9) COMP-5.
       01 HS-FOUND-IDX PIC S9(9) COMP-5.
       01 HS-SHORT-OUT PIC X(4194304).
       01 HS-SHORTOUTLEN PIC S9(9) COMP-5.
       01 HS-SHORTPRESENT PIC S9(4) COMP-5.
       01 HS-SHORTERR PIC X(512).
       01 HS-PIC-NODE PIC S9(9) COMP-5.
       01 HS-PIC-COUNT PIC S9(9) COMP-5.
       01 HS-PIC-IDX PIC S9(9) COMP-5.
       01 HS-PIC-ITEM PIC S9(9) COMP-5.
       LINKAGE SECTION.
       01 L-DIR PIC X(4096).
       01 L-DIRLEN PIC S9(9) COMP-5.
       01 L-SYSTEM PIC X(1048576).
       01 L-SYSTEMLEN PIC S9(9) COMP-5.
       01 L-SYSTEM-PRESENT PIC S9(4) COMP-5.
       01 L-OUT PIC X(4194304).
       01 L-OUTMAX PIC S9(9) COMP-5.
       01 L-OUTLEN PIC S9(9) COMP-5.
       01 L-ERR PIC X(512).
       01 L-LAST PIC X(1048576).
       01 L-LASTLEN PIC S9(9) COMP-5.
       01 L-LAST-PRESENT PIC S9(4) COMP-5.
       PROCEDURE DIVISION.
       ENTRY "HISTORY-RENDER" USING L-DIR L-DIRLEN L-SYSTEM
             L-SYSTEMLEN L-SYSTEM-PRESENT L-OUT L-OUTMAX L-OUTLEN
             L-ERR L-LAST L-LASTLEN L-LAST-PRESENT.
           MOVE SPACES TO L-ERR HS-ERR HS-JERR
           MOVE 0 TO L-OUTLEN HS-OUTLEN HS-FAIL HS-NEED-COMMA
           MOVE 0 TO HS-LAST-USER HS-LAST-LEN
           IF L-OUTMAX < 0 OR L-OUTMAX > HS-MAX-OUT
              MOVE "resource_limit: output capacity" TO HS-ERR
              MOVE 1 TO HS-FAIL
              PERFORM HS-FINISH
              GOBACK
           END-IF
           IF L-DIRLEN < 0 OR L-DIRLEN > 4096
              MOVE "resource_limit: path too long" TO HS-ERR
              MOVE 1 TO HS-FAIL
              PERFORM HS-FINISH
              GOBACK
           END-IF
           IF L-LAST-PRESENT = 1
              IF L-LASTLEN < 0 OR L-LASTLEN > HS-MAX-STR
                 MOVE "resource_limit: last instruction too large"
                   TO HS-ERR
                 MOVE 1 TO HS-FAIL
                 PERFORM HS-FINISH
                 GOBACK
              END-IF
           ELSE
              IF L-LAST-PRESENT NOT = 0
                 MOVE "invalid last_present flag" TO HS-ERR
                 MOVE 1 TO HS-FAIL
                 PERFORM HS-FINISH
                 GOBACK
              END-IF
           END-IF
           CALL "JOURNAL-READ" USING L-DIR L-DIRLEN L-ERR
             HS-TAILCODE HS-TAILOFF HS-TAILDETAIL
           IF L-ERR NOT = SPACES
              MOVE L-ERR TO HS-ERR
              MOVE 1 TO HS-FAIL
              PERFORM HS-FINISH
              GOBACK
           END-IF
           CALL "JOURNAL-RECORD-COUNT" USING HS-COUNT
           PERFORM HS-FIND-SHORT
           IF HS-FAIL = 1
              PERFORM HS-FINISH
              GOBACK
           END-IF
           MOVE "[" TO HS-LIT
           PERFORM HS-PUT-LIT
           IF L-SYSTEM-PRESENT = 1
              IF L-SYSTEMLEN < 0 OR L-SYSTEMLEN > HS-MAX-STR
                 MOVE "resource_limit: system prompt too large"
                   TO HS-ERR
                 MOVE 1 TO HS-FAIL
              ELSE
                 IF L-SYSTEMLEN > 0
                    PERFORM HS-EMIT-SYSTEM
                 END-IF
              END-IF
           ELSE
              IF L-SYSTEM-PRESENT NOT = 0
                 MOVE "invalid system_present flag" TO HS-ERR
                 MOVE 1 TO HS-FAIL
              END-IF
           END-IF
           MOVE 0 TO HS-IDX
           PERFORM UNTIL HS-IDX >= HS-COUNT OR HS-FAIL = 1
              ADD 1 TO HS-IDX
              CALL "JOURNAL-RECORD-KIND" USING HS-IDX HS-KIND
              EVALUATE HS-KIND
                 WHEN 3
                    PERFORM HS-RENDER-SAY
                 WHEN 5
                    PERFORM HS-RENDER-RECEIPT
              END-EVALUATE
           END-PERFORM
           IF HS-FAIL = 0
              IF L-LAST-PRESENT = 1
                 IF L-LASTLEN > 0
                    MOVE L-LAST(1:L-LASTLEN)
                      TO HS-LAST-BUF(1:L-LASTLEN)
                 END-IF
                 MOVE L-LASTLEN TO HS-LAST-LEN
                 PERFORM HS-TELL-LAST
              END-IF
           END-IF
           IF HS-FAIL = 0
              MOVE "]" TO HS-LIT
              PERFORM HS-PUT-LIT
           END-IF
           PERFORM HS-FINISH
           GOBACK.

       HS-FINISH.
           IF HS-FAIL = 1
              MOVE HS-ERR TO L-ERR
              MOVE 0 TO L-OUTLEN
           ELSE
              MOVE SPACES TO L-ERR
              MOVE HS-OUTLEN TO L-OUTLEN
           END-IF
           EXIT.

       HS-TRIM-LIT.
           MOVE 0 TO HS-LITLEN
           PERFORM VARYING HS-I FROM 256 BY -1 UNTIL HS-I < 1
              IF HS-LIT(HS-I:1) NOT = SPACE
                 MOVE HS-I TO HS-LITLEN
                 EXIT PERFORM
              END-IF
           END-PERFORM
           EXIT.

       HS-PUT-LIT.
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM HS-TRIM-LIT
           IF HS-LITLEN > 0
              IF HS-OUTLEN + HS-LITLEN > L-OUTMAX
                 MOVE "resource_limit: output exceeds capacity"
                   TO HS-ERR
                 MOVE 1 TO HS-FAIL
                 EXIT PARAGRAPH
              END-IF
              MOVE HS-LIT(1:HS-LITLEN)
                TO L-OUT(HS-OUTLEN + 1:HS-LITLEN)
              ADD HS-LITLEN TO HS-OUTLEN
           END-IF
           EXIT.

       HS-APPEND-ESC.
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF HS-ESCLEN > 0
              IF HS-OUTLEN + HS-ESCLEN > L-OUTMAX
                 MOVE "resource_limit: output exceeds capacity"
                   TO HS-ERR
                 MOVE 1 TO HS-FAIL
                 EXIT PARAGRAPH
              END-IF
              MOVE HS-ESC(1:HS-ESCLEN)
                TO L-OUT(HS-OUTLEN + 1:HS-ESCLEN)
              ADD HS-ESCLEN TO HS-OUTLEN
           END-IF
           EXIT.

       HS-ESCAPE-STR.
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO HS-JERR
           CALL "JSON-ESCAPE" USING HS-STR HS-STRLEN HS-ESC
             HS-ESC-MAX HS-ESCLEN HS-JERR
           IF HS-JERR NOT = SPACES
              MOVE "resource_limit: output exceeds capacity"
                TO HS-ERR
              MOVE 1 TO HS-FAIL
              EXIT PARAGRAPH
           END-IF
           PERFORM HS-APPEND-ESC
           EXIT.

       HS-ESCAPE-SYSTEM.
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO HS-JERR
           CALL "JSON-ESCAPE" USING L-SYSTEM L-SYSTEMLEN HS-ESC
             HS-ESC-MAX HS-ESCLEN HS-JERR
           IF HS-JERR NOT = SPACES
              MOVE "resource_limit: output exceeds capacity"
                TO HS-ERR
              MOVE 1 TO HS-FAIL
              EXIT PARAGRAPH
           END-IF
           PERFORM HS-APPEND-ESC
           EXIT.

       HS-ESCAPE-CONTENT.
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO HS-JERR
           CALL "JSON-ESCAPE" USING HS-CONTENT HS-CONTENTLEN
             HS-ESC HS-ESC-MAX HS-ESCLEN HS-JERR
           IF HS-JERR NOT = SPACES
              MOVE "resource_limit: output exceeds capacity"
                TO HS-ERR
              MOVE 1 TO HS-FAIL
              EXIT PARAGRAPH
           END-IF
           PERFORM HS-APPEND-ESC
           EXIT.

       HS-CONTENT-PUT-LIT.
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM HS-TRIM-LIT
           IF HS-LITLEN > 0
              IF HS-CONTENTLEN + HS-LITLEN > HS-MAX-CONTENT
                 MOVE "resource_limit: message content too large"
                   TO HS-ERR
                 MOVE 1 TO HS-FAIL
                 EXIT PARAGRAPH
              END-IF
              MOVE HS-LIT(1:HS-LITLEN)
                TO HS-CONTENT(HS-CONTENTLEN + 1:HS-LITLEN)
              ADD HS-LITLEN TO HS-CONTENTLEN
           END-IF
           EXIT.

       HS-CONTENT-PUT-SLICE.
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF HS-SLICE-LEN > 0
              IF HS-CONTENTLEN + HS-SLICE-LEN > HS-MAX-CONTENT
                 MOVE "resource_limit: message content too large"
                   TO HS-ERR
                 MOVE 1 TO HS-FAIL
                 EXIT PARAGRAPH
              END-IF
              MOVE HS-STR(HS-SLICE-START:HS-SLICE-LEN)
                TO HS-CONTENT(HS-CONTENTLEN + 1:HS-SLICE-LEN)
              ADD HS-SLICE-LEN TO HS-CONTENTLEN
           END-IF
           EXIT.

       HS-CONTENT-PUT-PIPED.
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO HS-POS
           PERFORM UNTIL HS-POS > HS-STRLEN OR HS-FAIL = 1
              MOVE HS-POS TO HS-SEG-START
              PERFORM UNTIL HS-POS > HS-STRLEN
                 MOVE HS-STR(HS-POS:1) TO HS-CH
                 IF HS-CH = "<"
                    IF HS-POS < HS-STRLEN
                       IF HS-STR(HS-POS + 1:1) = "/"
                          EXIT PERFORM
                       END-IF
                    END-IF
                 END-IF
                 ADD 1 TO HS-POS
              END-PERFORM
              IF HS-POS > HS-SEG-START
                 MOVE HS-SEG-START TO HS-SLICE-START
                 COMPUTE HS-SLICE-LEN = HS-POS - HS-SEG-START
                 PERFORM HS-CONTENT-PUT-SLICE
                 IF HS-FAIL = 1
                    EXIT PARAGRAPH
                 END-IF
              END-IF
              IF HS-POS <= HS-STRLEN
                 MOVE HS-ESCAPED-CLOSE TO HS-LIT
                 PERFORM HS-CONTENT-PUT-LIT
                 IF HS-FAIL = 1
                    EXIT PARAGRAPH
                 END-IF
                 ADD 2 TO HS-POS
              END-IF
           END-PERFORM
           EXIT.

       HS-STR-FROM-LIT.
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM HS-TRIM-LIT
           IF HS-LITLEN > HS-STRMAX
              MOVE "resource_limit: string too long" TO HS-ERR
              MOVE 1 TO HS-FAIL
              EXIT PARAGRAPH
           END-IF
           IF HS-LITLEN > 0
              MOVE HS-LIT(1:HS-LITLEN) TO HS-STR(1:HS-LITLEN)
           END-IF
           MOVE HS-LITLEN TO HS-STRLEN
           EXIT.

       HS-BEGIN-MESSAGE.
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF HS-NEED-COMMA = 1
              MOVE "," TO HS-LIT
              PERFORM HS-PUT-LIT
           END-IF
           MOVE 1 TO HS-NEED-COMMA
           EXIT.

       HS-EMIT-SYSTEM.
           PERFORM HS-BEGIN-MESSAGE
           MOVE '{"content":"' TO HS-LIT
           PERFORM HS-PUT-LIT
           PERFORM HS-ESCAPE-SYSTEM
           MOVE '","role":"system"}' TO HS-LIT
           PERFORM HS-PUT-LIT
           MOVE 0 TO HS-LAST-USER
           EXIT.

       HS-TELL-LAST.
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO HS-JERR
           CALL "JSON-ESCAPE" USING HS-LAST-BUF HS-LAST-LEN
             HS-ESC HS-ESC-MAX HS-ESCLEN HS-JERR
           IF HS-JERR NOT = SPACES
              MOVE "resource_limit: output exceeds capacity"
                TO HS-ERR
              MOVE 1 TO HS-FAIL
              EXIT PARAGRAPH
           END-IF
           IF HS-LAST-USER = 1
              IF HS-OUTLEN < 16
                 MOVE "invalid rendered history" TO HS-ERR
                 MOVE 1 TO HS-FAIL
                 EXIT PARAGRAPH
              END-IF
              SUBTRACT 16 FROM HS-OUTLEN
              MOVE HS-NL-ESC TO HS-LIT
              PERFORM HS-PUT-LIT
              PERFORM HS-APPEND-ESC
              MOVE '","role":"user"}' TO HS-LIT
              PERFORM HS-PUT-LIT
           ELSE
              PERFORM HS-BEGIN-MESSAGE
              MOVE '{"content":"' TO HS-LIT
              PERFORM HS-PUT-LIT
              PERFORM HS-APPEND-ESC
              MOVE '","role":"user"}' TO HS-LIT
              PERFORM HS-PUT-LIT
              MOVE 1 TO HS-LAST-USER
           END-IF
           EXIT.

       HS-APPLY-ASKED-LAST.
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO HS-INTENT-DONE
           COMPUTE HS-SCAN-INTENT = HS-IDX - 1
           PERFORM UNTIL HS-SCAN-INTENT < 1 OR HS-INTENT-DONE = 1
                         OR HS-FAIL = 1
              CALL "JOURNAL-RECORD-KIND" USING HS-SCAN-INTENT
                HS-INTENT-KIND
              IF HS-INTENT-KIND = 4
                 PERFORM HS-ASKED-LAST-FROM-INTENT
              END-IF
              SUBTRACT 1 FROM HS-SCAN-INTENT
           END-PERFORM
           EXIT.

       HS-ASKED-LAST-FROM-INTENT.
           IF HS-FAIL = 1 OR HS-INTENT-DONE = 1
              EXIT PARAGRAPH
           END-IF
           MOVE HS-SCAN-INTENT TO HS-LOAD-IDX
           PERFORM HS-LOAD-PAYLOAD
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE HS-ROOT TO HS-NODE
           MOVE "effect" TO HS-KEY
           MOVE 6 TO HS-KEYLEN
           PERFORM HS-FIND-REQ-OBJ
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE HS-CHILD TO HS-EFFECT-NODE
           MOVE HS-EFFECT-NODE TO HS-NODE
           MOVE "effect" TO HS-KEY
           MOVE 6 TO HS-KEYLEN
           PERFORM HS-FIND-REQ-STR
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF HS-STRLEN NOT = 5 OR HS-STR(1:5) NOT = "model"
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO HS-INTENT-DONE
           MOVE HS-EFFECT-NODE TO HS-NODE
           MOVE "params" TO HS-KEY
           MOVE 6 TO HS-KEYLEN
           PERFORM HS-LOOKUP
           IF HS-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING HS-CHILD HS-TYPE
           IF HS-TYPE NOT = 1
              EXIT PARAGRAPH
           END-IF
           MOVE HS-CHILD TO HS-NODE
           MOVE "last" TO HS-KEY
           MOVE 4 TO HS-KEYLEN
           PERFORM HS-LOOKUP
           IF HS-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING HS-CHILD HS-TYPE
           IF HS-TYPE NOT = 3
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO HS-JERR
           MOVE 0 TO HS-LAST-LEN
           CALL "JSON-GET-STRING" USING HS-CHILD HS-LAST-BUF
             HS-STRMAX HS-LAST-LEN HS-JERR
           IF HS-JERR NOT = SPACES
              MOVE "invalid record: string too long" TO HS-ERR
              MOVE 1 TO HS-FAIL
              EXIT PARAGRAPH
           END-IF
           PERFORM HS-TELL-LAST
           EXIT.

       HS-LOAD-PAYLOAD.
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO HS-PLOADERR
           CALL "JOURNAL-RECORD-PAYLOAD" USING HS-LOAD-IDX
             HS-PAYLOAD HS-PAYLOADMAX HS-PAYLOADLEN HS-PLOADERR
           IF HS-PLOADERR NOT = SPACES
              MOVE HS-PLOADERR TO HS-ERR
              MOVE 1 TO HS-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO HS-JERR
           CALL "JSON-PARSE" USING HS-PAYLOAD HS-PAYLOADLEN
             HS-ROOT HS-JERR HS-JERRPOS
           IF HS-ROOT = 0
              STRING "invalid record JSON: " FUNCTION TRIM(HS-JERR)
                DELIMITED BY SIZE INTO HS-ERR
              END-STRING
              MOVE 1 TO HS-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE HS-ROOT TO HS-NODE
           EXIT.

       HS-LOOKUP.
           CALL "JSON-FIND" USING HS-NODE HS-KEY HS-KEYLEN HS-CHILD
           EXIT.

       HS-READ-STRING.
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING HS-CHILD HS-TYPE
           IF HS-TYPE NOT = 3
              MOVE "invalid record: expected string" TO HS-ERR
              MOVE 1 TO HS-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO HS-JERR
           MOVE 0 TO HS-STRLEN
           CALL "JSON-GET-STRING" USING HS-CHILD HS-STR HS-STRMAX
             HS-STRLEN HS-JERR
           IF HS-JERR NOT = SPACES
              MOVE "invalid record: string too long" TO HS-ERR
              MOVE 1 TO HS-FAIL
              EXIT PARAGRAPH
           END-IF
           EXIT.

       HS-FIND-REQ-STR.
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM HS-LOOKUP
           IF HS-CHILD = 0
              MOVE "invalid record: missing string field" TO HS-ERR
              MOVE 1 TO HS-FAIL
              EXIT PARAGRAPH
           END-IF
           PERFORM HS-READ-STRING
           EXIT.

       HS-FIND-OPT-STR.
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO HS-PRESENT HS-STRLEN
           PERFORM HS-LOOKUP
           IF HS-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING HS-CHILD HS-TYPE
           IF HS-TYPE = 7
              EXIT PARAGRAPH
           END-IF
           IF HS-TYPE NOT = 3
              MOVE "invalid record: expected string or null"
                TO HS-ERR
              MOVE 1 TO HS-FAIL
              EXIT PARAGRAPH
           END-IF
           PERFORM HS-READ-STRING
           MOVE 1 TO HS-PRESENT
           EXIT.

       HS-FIND-REQ-OBJ.
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM HS-LOOKUP
           IF HS-CHILD = 0
              MOVE "invalid record: missing object field" TO HS-ERR
              MOVE 1 TO HS-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING HS-CHILD HS-TYPE
           IF HS-TYPE NOT = 1
              MOVE "invalid record: expected object" TO HS-ERR
              MOVE 1 TO HS-FAIL
              EXIT PARAGRAPH
           END-IF
           EXIT.

       HS-FIND-REQ-ARR.
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM HS-LOOKUP
           IF HS-CHILD = 0
              MOVE "invalid record: missing array field" TO HS-ERR
              MOVE 1 TO HS-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING HS-CHILD HS-TYPE
           IF HS-TYPE NOT = 2
              MOVE "invalid record: expected array" TO HS-ERR
              MOVE 1 TO HS-FAIL
              EXIT PARAGRAPH
           END-IF
           EXIT.

       HS-FIND-SHORT.
           MOVE 0 TO HS-SHORT-0
           MOVE 1 TO HS-SHORT-USER
           MOVE 1 TO HS-IDX
           PERFORM UNTIL HS-IDX > HS-COUNT OR HS-FAIL = 1
              CALL "JOURNAL-RECORD-KIND" USING HS-IDX HS-KIND
              IF HS-KIND = 11
                 MOVE HS-IDX TO HS-LOAD-IDX
                 PERFORM HS-LOAD-PAYLOAD
                 IF HS-FAIL = 0
                    MOVE HS-ROOT TO HS-NODE
                    MOVE "kept" TO HS-KEY
                    MOVE 4 TO HS-KEYLEN
                    PERFORM HS-LOOKUP
                    IF HS-CHILD = 0
                       COMPUTE HS-SHORT-0 = HS-IDX - 1
                       MOVE 1 TO HS-SHORT-USER
                    ELSE
                       CALL "JSON-TYPE" USING HS-CHILD HS-TYPE
                       IF HS-TYPE = 7
                          COMPUTE HS-SHORT-0 = HS-IDX - 1
                          MOVE 1 TO HS-SHORT-USER
                       ELSE
                          IF HS-TYPE = 1
                             MOVE HS-CHILD TO HS-NODE
                             MOVE "after" TO HS-KEY
                             MOVE 5 TO HS-KEYLEN
                             PERFORM HS-LOOKUP
                             COMPUTE HS-SHORT-0 = HS-IDX - 1
                             IF HS-CHILD > 0
                                CALL "JSON-TYPE" USING HS-CHILD HS-TYPE
                                IF HS-TYPE = 4
                                   CALL "JSON-GET-INT" USING HS-CHILD
                                     HS-SHORT-VAL HS-SHORT-OK
                                   IF HS-SHORT-OK = 1 AND
                                      HS-SHORT-VAL >= 0
                                      IF HS-SHORT-VAL < HS-SHORT-0
                                         MOVE HS-SHORT-VAL TO HS-SHORT-0
                                      END-IF
                                   END-IF
                                END-IF
                             END-IF
                             MOVE 0 TO HS-SHORT-USER
                          ELSE
                             COMPUTE HS-SHORT-0 = HS-IDX - 1
                             MOVE 1 TO HS-SHORT-USER
                          END-IF
                       END-IF
                    END-IF
                 END-IF
              END-IF
              ADD 1 TO HS-IDX
           END-PERFORM
           EXIT.

       HS-RENDER-SAY.
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE HS-IDX TO HS-LOAD-IDX
           PERFORM HS-LOAD-PAYLOAD
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO HS-CONTENTLEN HS-BY-LEAD HS-PRESENT
           MOVE "text" TO HS-KEY
           MOVE 4 TO HS-KEYLEN
           PERFORM HS-FIND-REQ-STR
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO HS-SLICE-START
           MOVE HS-STRLEN TO HS-SLICE-LEN
           PERFORM HS-CONTENT-PUT-SLICE
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE "by" TO HS-KEY
           MOVE 2 TO HS-KEYLEN
           PERFORM HS-FIND-OPT-STR
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF HS-PRESENT = 1 AND HS-STRLEN = 4
              IF HS-STR(1:4) = "lead"
                 MOVE 1 TO HS-BY-LEAD
              END-IF
           END-IF
           MOVE "piped" TO HS-KEY
           MOVE 5 TO HS-KEYLEN
           PERFORM HS-FIND-OPT-STR
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF HS-PRESENT = 1
              IF HS-BY-LEAD = 1
                 MOVE HS-LEAD-SEP TO HS-LIT
                 PERFORM HS-CONTENT-PUT-LIT
                 IF HS-FAIL = 1
                    EXIT PARAGRAPH
                 END-IF
                 MOVE 1 TO HS-SLICE-START
                 MOVE HS-STRLEN TO HS-SLICE-LEN
                 PERFORM HS-CONTENT-PUT-SLICE
              ELSE
                 MOVE HS-STDIN-OPEN TO HS-LIT
                 PERFORM HS-CONTENT-PUT-LIT
                 IF HS-FAIL = 1
                    EXIT PARAGRAPH
                 END-IF
                 PERFORM HS-CONTENT-PUT-PIPED
                 IF HS-FAIL = 1
                    EXIT PARAGRAPH
                 END-IF
                 MOVE HS-STDIN-CLOSE TO HS-LIT
                 PERFORM HS-CONTENT-PUT-LIT
              END-IF
           END-IF
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM HS-SAY-OMITTED-IMAGES
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM HS-BEGIN-MESSAGE
           MOVE '{"content":"' TO HS-LIT
           PERFORM HS-PUT-LIT
           PERFORM HS-ESCAPE-CONTENT
           MOVE '","role":"user"}' TO HS-LIT
           PERFORM HS-PUT-LIT
           MOVE 1 TO HS-LAST-USER
           EXIT.

       HS-SAY-OMITTED-IMAGES.
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF HS-SHORT-0 = 0 OR HS-IDX > HS-SHORT-0
              EXIT PARAGRAPH
           END-IF
           MOVE HS-ROOT TO HS-NODE
           MOVE "pictures" TO HS-KEY
           MOVE 8 TO HS-KEYLEN
           PERFORM HS-LOOKUP
           IF HS-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING HS-CHILD HS-TYPE
           IF HS-TYPE NOT = 2
              EXIT PARAGRAPH
           END-IF
           MOVE HS-CHILD TO HS-PIC-NODE
           CALL "JSON-ARRAY-COUNT" USING HS-PIC-NODE HS-PIC-COUNT
           IF HS-PIC-COUNT <= 0
              EXIT PARAGRAPH
           END-IF
           MOVE HS-LEAD-SEP TO HS-LIT
           PERFORM HS-CONTENT-PUT-LIT
           MOVE "[from Skein:" TO HS-LIT
           PERFORM HS-CONTENT-PUT-LIT
           IF HS-SHORT-USER = 1
              MOVE " the user" TO HS-LIT
           ELSE
              MOVE " Skein" TO HS-LIT
           END-IF
           PERFORM HS-CONTENT-PUT-LIT
           MOVE " omitted the attached images to free context:"
             TO HS-LIT
           PERFORM HS-CONTENT-PUT-LIT
           PERFORM VARYING HS-PIC-IDX FROM 1 BY 1
              UNTIL HS-PIC-IDX > HS-PIC-COUNT OR HS-FAIL = 1
              CALL "JSON-ARRAY-AT" USING HS-PIC-NODE HS-PIC-IDX
                HS-PIC-ITEM
              IF HS-PIC-ITEM = 0
                 MOVE "invalid record: missing array item" TO HS-ERR
                 MOVE 1 TO HS-FAIL
                 EXIT PERFORM
              END-IF
              CALL "JSON-TYPE" USING HS-PIC-ITEM HS-TYPE
              IF HS-TYPE NOT = 1
                 MOVE "invalid record: expected object" TO HS-ERR
                 MOVE 1 TO HS-FAIL
                 EXIT PERFORM
              END-IF
              IF HS-PIC-IDX = 1
                 MOVE " " TO HS-STR(1:1)
                 MOVE 1 TO HS-SLICE-START
                 MOVE 1 TO HS-SLICE-LEN
              ELSE
                 MOVE ", " TO HS-STR(1:2)
                 MOVE 1 TO HS-SLICE-START
                 MOVE 2 TO HS-SLICE-LEN
              END-IF
              PERFORM HS-CONTENT-PUT-SLICE
              MOVE HS-PIC-ITEM TO HS-NODE
              MOVE "name" TO HS-KEY
              MOVE 4 TO HS-KEYLEN
              PERFORM HS-LOOKUP
              IF HS-CHILD = 0
                 MOVE "invalid record: missing string field"
                   TO HS-ERR
                 MOVE 1 TO HS-FAIL
                 EXIT PERFORM
              END-IF
              PERFORM HS-READ-STRING
              IF HS-FAIL = 1
                 EXIT PERFORM
              END-IF
              MOVE 1 TO HS-SLICE-START
              MOVE HS-STRLEN TO HS-SLICE-LEN
              PERFORM HS-CONTENT-PUT-SLICE
           END-PERFORM
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE "]" TO HS-LIT
           PERFORM HS-CONTENT-PUT-LIT
           EXIT.

       HS-RENDER-RECEIPT.
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE HS-IDX TO HS-LOAD-IDX
           PERFORM HS-LOAD-PAYLOAD
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE "outcome" TO HS-KEY
           MOVE 7 TO HS-KEYLEN
           PERFORM HS-FIND-REQ-OBJ
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE HS-CHILD TO HS-OUTCOME-NODE
           MOVE HS-OUTCOME-NODE TO HS-NODE
           MOVE "outcome" TO HS-KEY
           MOVE 7 TO HS-KEYLEN
           PERFORM HS-FIND-REQ-STR
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF HS-STRLEN NOT = 5 OR HS-STR(1:5) NOT = "model"
              EXIT PARAGRAPH
           END-IF
           MOVE HS-OUTCOME-NODE TO HS-NODE
           MOVE "status" TO HS-KEY
           MOVE 6 TO HS-KEYLEN
           PERFORM HS-FIND-REQ-STR
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF HS-STRLEN NOT = 9 OR HS-STR(1:9) NOT = "completed"
              EXIT PARAGRAPH
           END-IF
           MOVE HS-OUTCOME-NODE TO HS-NODE
           MOVE "text" TO HS-KEY
           MOVE 4 TO HS-KEYLEN
           PERFORM HS-FIND-REQ-STR
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE HS-STRLEN TO HS-CONTENTLEN
           IF HS-STRLEN > 0
              MOVE HS-STR(1:HS-STRLEN)
                TO HS-CONTENT(1:HS-STRLEN)
           END-IF
           MOVE HS-OUTCOME-NODE TO HS-NODE
           MOVE "tool_calls" TO HS-KEY
           MOVE 10 TO HS-KEYLEN
           PERFORM HS-FIND-REQ-ARR
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE HS-CHILD TO HS-CALLS-NODE
           CALL "JSON-ARRAY-COUNT" USING HS-CALLS-NODE HS-CALL-COUNT
           IF HS-CALL-COUNT = 0
              PERFORM HS-APPLY-ASKED-LAST
              IF HS-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
              PERFORM HS-EMIT-ASSISTANT-TEXT
              EXIT PARAGRAPH
           END-IF
           IF HS-CALL-COUNT > HS-MAX-CALLS
              MOVE "resource_limit: tool call count" TO HS-ERR
              MOVE 1 TO HS-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO HS-CALL-USED
           PERFORM VARYING HS-CALL-IDX FROM 1 BY 1
              UNTIL HS-CALL-IDX > HS-CALL-COUNT OR HS-FAIL = 1
              CALL "JSON-ARRAY-AT" USING HS-CALLS-NODE HS-CALL-IDX
                HS-ITEM-NODE
              IF HS-ITEM-NODE = 0
                 MOVE "invalid record: missing tool call"
                   TO HS-ERR
                 MOVE 1 TO HS-FAIL
              ELSE
                 PERFORM HS-EXTRACT-CALL
              END-IF
           END-PERFORM
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM HS-APPLY-ASKED-LAST
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM HS-EMIT-ASSISTANT-CALLS
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING HS-CALL-IDX FROM 1 BY 1
              UNTIL HS-CALL-IDX > HS-CALL-COUNT OR HS-FAIL = 1
              PERFORM HS-EMIT-TOOL-MESSAGE
           END-PERFORM
           EXIT.

       HS-EMIT-ASSISTANT-TEXT.
           PERFORM HS-BEGIN-MESSAGE
           MOVE '{"content":"' TO HS-LIT
           PERFORM HS-PUT-LIT
           PERFORM HS-ESCAPE-CONTENT
           MOVE '","role":"assistant"}' TO HS-LIT
           PERFORM HS-PUT-LIT
           MOVE 0 TO HS-LAST-USER
           EXIT.

       HS-POOL-APPEND.
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF HS-CALL-USED + HS-STRLEN > HS-MAX-POOL
              MOVE "resource_limit: tool call data too large"
                TO HS-ERR
              MOVE 1 TO HS-FAIL
              EXIT PARAGRAPH
           END-IF
           IF HS-STRLEN = 0
              MOVE 1 TO HS-POOL-OFF
              MOVE 0 TO HS-POOL-LEN
           ELSE
              COMPUTE HS-POOL-OFF = HS-CALL-USED + 1
              MOVE HS-STRLEN TO HS-POOL-LEN
              MOVE HS-STR(1:HS-STRLEN)
                TO HS-CALL-POOL(HS-POOL-OFF:HS-STRLEN)
              ADD HS-STRLEN TO HS-CALL-USED
           END-IF
           EXIT.

       HS-EXTRACT-CALL.
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE HS-ITEM-NODE TO HS-NODE
           MOVE "id" TO HS-KEY
           MOVE 2 TO HS-KEYLEN
           PERFORM HS-FIND-REQ-STR
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM HS-POOL-APPEND
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE HS-POOL-OFF TO HS-C-ID-OFF(HS-CALL-IDX)
           MOVE HS-POOL-LEN TO HS-C-ID-LEN(HS-CALL-IDX)
           MOVE HS-ITEM-NODE TO HS-NODE
           MOVE "type" TO HS-KEY
           MOVE 4 TO HS-KEYLEN
           PERFORM HS-FIND-REQ-STR
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM HS-POOL-APPEND
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE HS-POOL-OFF TO HS-C-TYPE-OFF(HS-CALL-IDX)
           MOVE HS-POOL-LEN TO HS-C-TYPE-LEN(HS-CALL-IDX)
           MOVE HS-ITEM-NODE TO HS-NODE
           MOVE "function" TO HS-KEY
           MOVE 8 TO HS-KEYLEN
           PERFORM HS-FIND-REQ-OBJ
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE HS-CHILD TO HS-FUNC-NODE
           MOVE HS-FUNC-NODE TO HS-NODE
           MOVE "arguments" TO HS-KEY
           MOVE 9 TO HS-KEYLEN
           PERFORM HS-FIND-REQ-STR
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM HS-POOL-APPEND
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE HS-POOL-OFF TO HS-C-ARGS-OFF(HS-CALL-IDX)
           MOVE HS-POOL-LEN TO HS-C-ARGS-LEN(HS-CALL-IDX)
           MOVE HS-FUNC-NODE TO HS-NODE
           MOVE "name" TO HS-KEY
           MOVE 4 TO HS-KEYLEN
           PERFORM HS-FIND-REQ-STR
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM HS-POOL-APPEND
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE HS-POOL-OFF TO HS-C-NAME-OFF(HS-CALL-IDX)
           MOVE HS-POOL-LEN TO HS-C-NAME-LEN(HS-CALL-IDX)
           EXIT.

       HS-PUT-POOL-ESC.
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF HS-SLICE-LEN > HS-STRMAX
              MOVE "resource_limit: string too long" TO HS-ERR
              MOVE 1 TO HS-FAIL
              EXIT PARAGRAPH
           END-IF
           IF HS-SLICE-LEN = 0
              MOVE 0 TO HS-STRLEN
           ELSE
              MOVE HS-CALL-POOL(HS-SLICE-OFF:HS-SLICE-LEN)
                TO HS-STR(1:HS-SLICE-LEN)
              MOVE HS-SLICE-LEN TO HS-STRLEN
           END-IF
           PERFORM HS-ESCAPE-STR
           EXIT.

       HS-EMIT-ASSISTANT-CALLS.
           PERFORM HS-BEGIN-MESSAGE
           IF HS-CONTENTLEN > 0
              MOVE '{"content":"' TO HS-LIT
              PERFORM HS-PUT-LIT
              PERFORM HS-ESCAPE-CONTENT
              MOVE '","role":"assistant","tool_calls":[' TO HS-LIT
              PERFORM HS-PUT-LIT
           ELSE
              MOVE '{"role":"assistant","tool_calls":[' TO HS-LIT
              PERFORM HS-PUT-LIT
           END-IF
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING HS-CALL-IDX FROM 1 BY 1
              UNTIL HS-CALL-IDX > HS-CALL-COUNT OR HS-FAIL = 1
              IF HS-CALL-IDX > 1
                 MOVE "," TO HS-LIT
                 PERFORM HS-PUT-LIT
              END-IF
              MOVE '{"function":{"arguments":"' TO HS-LIT
              PERFORM HS-PUT-LIT
              MOVE HS-C-ARGS-OFF(HS-CALL-IDX) TO HS-SLICE-OFF
              MOVE HS-C-ARGS-LEN(HS-CALL-IDX) TO HS-SLICE-LEN
              PERFORM HS-PUT-POOL-ESC
              MOVE '","name":"' TO HS-LIT
              PERFORM HS-PUT-LIT
              MOVE HS-C-NAME-OFF(HS-CALL-IDX) TO HS-SLICE-OFF
              MOVE HS-C-NAME-LEN(HS-CALL-IDX) TO HS-SLICE-LEN
              PERFORM HS-PUT-POOL-ESC
              MOVE '"},"id":"' TO HS-LIT
              PERFORM HS-PUT-LIT
              MOVE HS-C-ID-OFF(HS-CALL-IDX) TO HS-SLICE-OFF
              MOVE HS-C-ID-LEN(HS-CALL-IDX) TO HS-SLICE-LEN
              PERFORM HS-PUT-POOL-ESC
              MOVE '","type":"' TO HS-LIT
              PERFORM HS-PUT-LIT
              MOVE HS-C-TYPE-OFF(HS-CALL-IDX) TO HS-SLICE-OFF
              MOVE HS-C-TYPE-LEN(HS-CALL-IDX) TO HS-SLICE-LEN
              PERFORM HS-PUT-POOL-ESC
              MOVE '"}' TO HS-LIT
              PERFORM HS-PUT-LIT
           END-PERFORM
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE ']}' TO HS-LIT
           PERFORM HS-PUT-LIT
           MOVE 0 TO HS-LAST-USER
           EXIT.

      * Each tool call scans the model receipt's bounded after-window
      * (journal cap 4 MiB and 8192 records, call cap 4096). The window
      * normally contains only that receipt's own tool intents and
      * receipts, and the code keeps the Rust answers() semantics simple
      * by re-reading the window instead of caching decoded records.
       HS-EMIT-TOOL-MESSAGE.
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE HS-C-ID-OFF(HS-CALL-IDX) TO HS-CUR-ID-OFF
           MOVE HS-C-ID-LEN(HS-CALL-IDX) TO HS-CUR-ID-LEN
           MOVE HS-C-NAME-OFF(HS-CALL-IDX) TO HS-CUR-NAME-OFF
           MOVE HS-C-NAME-LEN(HS-CALL-IDX) TO HS-CUR-NAME-LEN
           MOVE 0 TO HS-FOUND-INTENT
           COMPUTE HS-SCAN-IDX = HS-IDX + 1
           MOVE 0 TO HS-SCAN-DONE
           PERFORM UNTIL HS-SCAN-IDX > HS-COUNT OR HS-SCAN-DONE = 1
                 OR HS-FAIL = 1 OR HS-FOUND-INTENT = 1
              PERFORM HS-SCAN-STEP-INTENT
              ADD 1 TO HS-SCAN-IDX
           END-PERFORM
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF HS-FOUND-INTENT = 0
              MOVE SPACES TO HS-LIT
              STRING '{"error":"not_run: the run stopped '
                'before this call"}' DELIMITED BY SIZE INTO HS-LIT
              END-STRING
              PERFORM HS-STR-FROM-LIT
              PERFORM HS-EMIT-TOOL-FIELDS
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO HS-FOUND-CONTENT HS-FOUND-IDX
           COMPUTE HS-SCAN-IDX = HS-IDX + 1
           MOVE 0 TO HS-SCAN-DONE
           PERFORM UNTIL HS-SCAN-IDX > HS-COUNT OR HS-SCAN-DONE = 1
                 OR HS-FAIL = 1 OR HS-FOUND-CONTENT = 1
              PERFORM HS-SCAN-STEP-CONTENT
              ADD 1 TO HS-SCAN-IDX
           END-PERFORM
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF HS-FOUND-CONTENT = 1
              IF HS-FOUND-IDX <= HS-SHORT-0
                 IF NOT (HS-CUR-NAME-LEN = 8 AND
                    HS-CALL-POOL(HS-CUR-NAME-OFF:HS-CUR-NAME-LEN)
                       = "delegate")
                    PERFORM HS-APPLY-SHORTEN
                    IF HS-FAIL = 1
                       EXIT PARAGRAPH
                    END-IF
                 END-IF
              END-IF
              PERFORM HS-EMIT-TOOL-FIELDS
           ELSE
              MOVE SPACES TO HS-LIT
              STRING '{"error":"outcome_unknown: the run '
                'stopped during this call; it was not repeated"}'
                DELIMITED BY SIZE INTO HS-LIT
              END-STRING
              PERFORM HS-STR-FROM-LIT
              PERFORM HS-EMIT-TOOL-FIELDS
           END-IF
           EXIT.

       HS-APPLY-SHORTEN.
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO HS-SHORTPRESENT HS-SHORTOUTLEN
           MOVE SPACES TO HS-SHORTERR
           CALL "CONTEXT-SHORTENED" USING HS-STR HS-STRLEN
             HS-SHORT-USER HS-SHORT-OUT HS-SHORTOUTLEN
             HS-SHORTPRESENT HS-SHORTERR
           IF HS-SHORTERR NOT = SPACES
              MOVE HS-SHORTERR TO HS-ERR
              MOVE 1 TO HS-FAIL
              EXIT PARAGRAPH
           END-IF
           IF HS-SHORTPRESENT = 1
              IF HS-SHORTOUTLEN > HS-STRMAX
                 MOVE "resource_limit: string too long" TO HS-ERR
                 MOVE 1 TO HS-FAIL
                 EXIT PARAGRAPH
              END-IF
              IF HS-SHORTOUTLEN > 0
                 MOVE HS-SHORT-OUT(1:HS-SHORTOUTLEN)
                   TO HS-STR(1:HS-SHORTOUTLEN)
              END-IF
              MOVE HS-SHORTOUTLEN TO HS-STRLEN
           END-IF
           EXIT.

       HS-EMIT-TOOL-FIELDS.
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM HS-BEGIN-MESSAGE
           MOVE '{"content":"' TO HS-LIT
           PERFORM HS-PUT-LIT
           PERFORM HS-ESCAPE-STR
           MOVE '","name":"' TO HS-LIT
           PERFORM HS-PUT-LIT
           MOVE HS-CUR-NAME-OFF TO HS-SLICE-OFF
           MOVE HS-CUR-NAME-LEN TO HS-SLICE-LEN
           PERFORM HS-PUT-POOL-ESC
           MOVE '","role":"tool","tool_call_id":"' TO HS-LIT
           PERFORM HS-PUT-LIT
           MOVE HS-CUR-ID-OFF TO HS-SLICE-OFF
           MOVE HS-CUR-ID-LEN TO HS-SLICE-LEN
           PERFORM HS-PUT-POOL-ESC
           MOVE '"}' TO HS-LIT
           PERFORM HS-PUT-LIT
           MOVE 0 TO HS-LAST-USER
           EXIT.

       HS-SCAN-STEP-INTENT.
           IF HS-FAIL = 1 OR HS-SCAN-DONE = 1 OR HS-FOUND-INTENT = 1
              EXIT PARAGRAPH
           END-IF
           CALL "JOURNAL-RECORD-KIND" USING HS-SCAN-IDX HS-SCAN-KIND
           EVALUATE HS-SCAN-KIND
              WHEN 3
                 MOVE 1 TO HS-SCAN-DONE
              WHEN 4
                 PERFORM HS-SCAN-INTENT-RECORD
              WHEN 5
                 PERFORM HS-SCAN-STOP-RECEIPT
           END-EVALUATE
           EXIT.

       HS-SCAN-STEP-CONTENT.
           IF HS-FAIL = 1 OR HS-SCAN-DONE = 1 OR HS-FOUND-CONTENT = 1
              EXIT PARAGRAPH
           END-IF
           CALL "JOURNAL-RECORD-KIND" USING HS-SCAN-IDX HS-SCAN-KIND
           EVALUATE HS-SCAN-KIND
              WHEN 3
                 MOVE 1 TO HS-SCAN-DONE
              WHEN 5
                 PERFORM HS-SCAN-CONTENT-RECEIPT
           END-EVALUATE
           EXIT.

       HS-SCAN-STOP-RECEIPT.
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE HS-SCAN-IDX TO HS-LOAD-IDX
           PERFORM HS-LOAD-PAYLOAD
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE "outcome" TO HS-KEY
           MOVE 7 TO HS-KEYLEN
           PERFORM HS-FIND-REQ-OBJ
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE HS-CHILD TO HS-OUTCOME-NODE
           MOVE HS-OUTCOME-NODE TO HS-NODE
           MOVE "outcome" TO HS-KEY
           MOVE 7 TO HS-KEYLEN
           PERFORM HS-FIND-REQ-STR
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF HS-STRLEN NOT = 5 OR HS-STR(1:5) NOT = "model"
              EXIT PARAGRAPH
           END-IF
           MOVE HS-OUTCOME-NODE TO HS-NODE
           MOVE "status" TO HS-KEY
           MOVE 6 TO HS-KEYLEN
           PERFORM HS-FIND-REQ-STR
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF HS-STRLEN = 9 AND HS-STR(1:9) = "completed"
              MOVE 1 TO HS-SCAN-DONE
           END-IF
           EXIT.

       HS-SCAN-INTENT-RECORD.
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE HS-SCAN-IDX TO HS-LOAD-IDX
           PERFORM HS-LOAD-PAYLOAD
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE "effect" TO HS-KEY
           MOVE 6 TO HS-KEYLEN
           PERFORM HS-FIND-REQ-OBJ
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE HS-CHILD TO HS-EFFECT-NODE
           MOVE HS-EFFECT-NODE TO HS-NODE
           MOVE "effect" TO HS-KEY
           MOVE 6 TO HS-KEYLEN
           PERFORM HS-FIND-REQ-STR
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF HS-STRLEN NOT = 4 OR HS-STR(1:4) NOT = "tool"
              EXIT PARAGRAPH
           END-IF
           MOVE HS-EFFECT-NODE TO HS-NODE
           MOVE "id" TO HS-KEY
           MOVE 2 TO HS-KEYLEN
           PERFORM HS-FIND-REQ-STR
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE HS-CUR-ID-OFF TO HS-SLICE-OFF
           MOVE HS-CUR-ID-LEN TO HS-SLICE-LEN
           PERFORM HS-COMPARE-POOL-STR
           IF HS-FAIL = 1 OR HS-MATCH NOT = 1
              EXIT PARAGRAPH
           END-IF
           MOVE HS-ROOT TO HS-NODE
           MOVE "id" TO HS-KEY
           MOVE 2 TO HS-KEYLEN
           PERFORM HS-FIND-REQ-STR
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE HS-STRLEN TO HS-INTENT-IDLEN
           IF HS-STRLEN > 0
              MOVE HS-STR(1:HS-STRLEN)
                TO HS-INTENT-ID(1:HS-STRLEN)
           END-IF
           MOVE 1 TO HS-FOUND-INTENT
           EXIT.

       HS-COMPARE-POOL-STR.
           MOVE 0 TO HS-MATCH
           IF HS-SLICE-LEN NOT = HS-STRLEN
              EXIT PARAGRAPH
           END-IF
           IF HS-SLICE-LEN = 0
              MOVE 1 TO HS-MATCH
              EXIT PARAGRAPH
           END-IF
           IF HS-SLICE-LEN > HS-STRMAX
              MOVE "resource_limit: string too long" TO HS-ERR
              MOVE 1 TO HS-FAIL
              EXIT PARAGRAPH
           END-IF
           IF HS-CALL-POOL(HS-SLICE-OFF:HS-SLICE-LEN)
              = HS-STR(1:HS-STRLEN)
              MOVE 1 TO HS-MATCH
           END-IF
           EXIT.

       HS-SCAN-CONTENT-RECEIPT.
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE HS-SCAN-IDX TO HS-LOAD-IDX
           PERFORM HS-LOAD-PAYLOAD
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE "outcome" TO HS-KEY
           MOVE 7 TO HS-KEYLEN
           PERFORM HS-FIND-REQ-OBJ
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE HS-CHILD TO HS-OUTCOME-NODE
           MOVE HS-OUTCOME-NODE TO HS-NODE
           MOVE "outcome" TO HS-KEY
           MOVE 7 TO HS-KEYLEN
           PERFORM HS-FIND-REQ-STR
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF HS-STRLEN = 5 AND HS-STR(1:5) = "model"
              MOVE HS-OUTCOME-NODE TO HS-NODE
              MOVE "status" TO HS-KEY
              MOVE 6 TO HS-KEYLEN
              PERFORM HS-FIND-REQ-STR
              IF HS-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
              IF HS-STRLEN = 9 AND HS-STR(1:9) = "completed"
                 MOVE 1 TO HS-SCAN-DONE
              END-IF
              EXIT PARAGRAPH
           END-IF
           IF HS-STRLEN NOT = 4 OR HS-STR(1:4) NOT = "tool"
              EXIT PARAGRAPH
           END-IF
           MOVE HS-ROOT TO HS-NODE
           MOVE "id" TO HS-KEY
           MOVE 2 TO HS-KEYLEN
           PERFORM HS-FIND-REQ-STR
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO HS-MATCH
           IF HS-STRLEN = HS-INTENT-IDLEN
              IF HS-STRLEN = 0
                 MOVE 1 TO HS-MATCH
              ELSE
                 IF HS-STR(1:HS-STRLEN)
                    = HS-INTENT-ID(1:HS-INTENT-IDLEN)
                    MOVE 1 TO HS-MATCH
                 END-IF
              END-IF
           END-IF
           IF HS-MATCH NOT = 1
              EXIT PARAGRAPH
           END-IF
           MOVE HS-OUTCOME-NODE TO HS-NODE
           MOVE "content" TO HS-KEY
           MOVE 7 TO HS-KEYLEN
           PERFORM HS-FIND-REQ-STR
           IF HS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE HS-SCAN-IDX TO HS-FOUND-IDX
           MOVE 1 TO HS-FOUND-CONTENT
           EXIT.

       END PROGRAM HISTORY.
