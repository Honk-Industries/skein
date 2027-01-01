       IDENTIFICATION DIVISION.
       PROGRAM-ID. LEAD-POLICY.
      * Lead-side delegate tool schema and preparation policy.
      * Matches Rust subagents::tool_schema and Lead::prepare for the
      * supported local-view, non-online configuration.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 DP-INMAX PIC S9(9) COMP-5 VALUE 4194304.
       01 DP-IN PIC X(4194304).
       01 DP-INLEN PIC S9(9) COMP-5.
       01 DP-OUT PIC X(4194304).
       01 DP-OUTLEN PIC S9(9) COMP-5.
       01 DP-OUTMAX PIC S9(9) COMP-5 VALUE 4194304.
       01 DP-DESC PIC X(65536).
       01 DP-DESCLEN PIC S9(9) COMP-5.
       01 DP-LIT PIC X(16384).
       01 DP-LITLEN PIC S9(9) COMP-5.
       01 DP-TMP PIC X(65536).
       01 DP-TMPLEN PIC S9(9) COMP-5.
       01 DP-STR PIC X(4194304).
       01 DP-STRLEN PIC S9(9) COMP-5.
       01 DP-ESC PIC X(4194304).
       01 DP-ESCLEN PIC S9(9) COMP-5.
       01 DP-ESC-MAX PIC S9(9) COMP-5 VALUE 4194304.
       01 DP-ERR PIC X(512).
       01 DP-FAIL PIC S9(4) COMP-5.
       01 DP-RC PIC S9(9) COMP-5.
       01 DP-I PIC S9(9) COMP-5.
       01 DP-J PIC S9(9) COMP-5.
       01 DP-N PIC S9(9) COMP-5.
       01 DP-ROOT PIC S9(9) COMP-5.
       01 DP-CHILD PIC S9(9) COMP-5.
       01 DP-CHILD2 PIC S9(9) COMP-5.
       01 DP-ARRAY-NODE PIC S9(9) COMP-5.
       01 DP-ITEM PIC S9(9) COMP-5.
       01 DP-TYPE PIC S9(9) COMP-5.
       01 DP-CNT PIC S9(9) COMP-5.
       01 DP-OK PIC S9(9) COMP-5.
       01 DP-VAL PIC S9(18) COMP-5.
       01 DP-KEY PIC X(256).
       01 DP-KEYLEN PIC S9(9) COMP-5.
       01 DP-JERR PIC X(32).
       01 DP-JERRPOS PIC S9(9) COMP-5.
       01 DP-FMT-VAL PIC 9(18) COMP-5.
       01 DP-FMT-D PIC Z(17)9.
       01 DP-FMT-X PIC X(18).
       01 DP-FMT-S PIC X(32).
       01 DP-FMT-SLEN PIC S9(9) COMP-5.
       01 DP-FJ PIC S9(9) COMP-5.
       01 DP-FN PIC S9(9) COMP-5.
       01 DP-PTR PIC S9(9) COMP-5.
       01 DP-CONST-ID PIC S9(9) COMP-5.
       01 DP-CONST-LEN PIC S9(9) COMP-5.
       01 DP-OUT-J PIC S9(9) COMP-5.
       01 DP-ARR-J PIC S9(9) COMP-5.
       01 DP-COMMA PIC S9(4) COMP-5.
       01 DP-HAS-FILES PIC S9(4) COMP-5.
       01 DP-WRITES PIC S9(4) COMP-5.
       01 DP-HAS-SPECIALISTS PIC S9(4) COMP-5.
       01 DP-HAS-MODEL PIC S9(4) COMP-5.
       01 DP-DELEG-PRESENT PIC S9(4) COMP-5.
       01 DP-DELEG-LEN PIC S9(9) COMP-5.
       01 DP-DELEG PIC X(32).
       01 DP-OFFER-COUNT PIC S9(9) COMP-5.
       01 DP-OFFERS.
          05 DP-OF OCCURS 64.
             10 DP-OF-ROUTE PIC X(256).
             10 DP-OF-ROUTELEN PIC S9(9) COMP-5.
             10 DP-OF-WORDS PIC X(4096).
             10 DP-OF-WORDSLEN PIC S9(9) COMP-5.
       01 DP-SPEC-COUNT PIC S9(9) COMP-5.
       01 DP-SPECS.
          05 DP-SP OCCURS 64.
             10 DP-SP-ROLE PIC X(256).
             10 DP-SP-ROLELEN PIC S9(9) COMP-5.
             10 DP-SP-SUMMARY PIC X(8192).
             10 DP-SP-SUMMARYLEN PIC S9(9) COMP-5.
       01 DP-LIM-REQ PIC S9(18) COMP-5.
       01 DP-LIM-SUBREQ PIC S9(18) COMP-5.
       01 DP-SYS-ERR PIC X(512).
       01 DP-SYS-ERRPOS PIC S9(9) COMP-5.
       01 DP-SYS-ROOT PIC S9(9) COMP-5.
       01 DP-SYS-CHILD PIC S9(9) COMP-5.
       01 DP-SYS-TYPE PIC S9(9) COMP-5.
       01 DP-SYS-CNT PIC S9(9) COMP-5.
       01 DP-SYS-KEY PIC X(256).
       01 DP-SYS-KEYLEN PIC S9(9) COMP-5.
       01 DP-SYS-ITEM PIC S9(9) COMP-5.
       01 DP-SYS-VAL PIC S9(18) COMP-5.
       01 DP-SYS-OK PIC S9(9) COMP-5.
       01 DP-SYS-STR PIC X(65536).
       01 DP-SYS-STRLEN PIC S9(9) COMP-5.

       LINKAGE SECTION.
       01 L-SETTINGS PIC X(4194304).
       01 L-SETTINGSLEN PIC S9(9) COMP-5.
       01 L-SCHEMA PIC X(1048576).
       01 L-SCHEMA-MAX PIC S9(9) COMP-5.
       01 L-SCHEMA-LEN PIC S9(9) COMP-5.
       01 L-ERR PIC X(512).
       PROCEDURE DIVISION.
       ENTRY "DELEGATE-SCHEMA" USING L-SETTINGS L-SETTINGSLEN
             L-SCHEMA L-SCHEMA-MAX L-SCHEMA-LEN L-ERR.
           MOVE SPACES TO L-ERR L-SCHEMA
           MOVE 0 TO L-SCHEMA-LEN DP-FAIL DP-OUTLEN
           MOVE 0 TO DP-OFFER-COUNT DP-SPEC-COUNT
           MOVE 0 TO DP-WRITES DP-HAS-SPECIALISTS DP-HAS-MODEL
           MOVE 0 TO DP-DELEG-PRESENT DP-DELEG-LEN
           MOVE 20 TO DP-LIM-REQ
           MOVE 100 TO DP-LIM-SUBREQ
           MOVE 1 TO DP-HAS-FILES
           IF L-SETTINGSLEN < 1 OR L-SETTINGSLEN > DP-INMAX
              MOVE "settings JSON invalid length" TO L-ERR
              GOBACK
           END-IF
           MOVE L-SETTINGS(1:L-SETTINGSLEN)
             TO DP-IN(1:L-SETTINGSLEN)
           MOVE L-SETTINGSLEN TO DP-INLEN
           PERFORM DP-PARSE-SETTINGS
           IF DP-FAIL = 1
              MOVE DP-ERR TO L-ERR
              GOBACK
           END-IF
           IF DP-OFFER-COUNT = 0
              GOBACK
           END-IF
           IF DP-SPEC-COUNT > 0
              MOVE 1 TO DP-HAS-SPECIALISTS
           END-IF
           IF DP-OFFER-COUNT > 1 AND DP-HAS-SPECIALISTS = 0
              MOVE 1 TO DP-HAS-MODEL
           END-IF
           PERFORM DP-BUILD-SCHEMA
           IF DP-FAIL = 1
              MOVE DP-ERR TO L-ERR
              GOBACK
           END-IF
           IF DP-OUTLEN > L-SCHEMA-MAX
              MOVE "resource_limit: delegate schema too large"
                TO L-ERR
              GOBACK
           END-IF
           MOVE DP-OUT(1:DP-OUTLEN) TO L-SCHEMA(1:DP-OUTLEN)
           MOVE DP-OUTLEN TO L-SCHEMA-LEN
           GOBACK.

       DP-PARSE-SETTINGS.
           MOVE SPACES TO DP-JERR
           CALL "JSON-PARSE" USING DP-IN DP-INLEN DP-ROOT DP-JERR
             DP-JERRPOS
           IF DP-ROOT = 0
              MOVE 1 TO DP-FAIL
              MOVE "invalid settings JSON" TO DP-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE "subagents" TO DP-KEY
           MOVE 9 TO DP-KEYLEN
           PERFORM DP-FIND
           IF DP-CHILD > 0
              PERFORM DP-PARSE-OFFERS
           END-IF
           MOVE "specialists" TO DP-KEY
           MOVE 11 TO DP-KEYLEN
           PERFORM DP-FIND
           IF DP-CHILD > 0
              PERFORM DP-PARSE-SPECS
           END-IF
           MOVE "view" TO DP-KEY
           MOVE 4 TO DP-KEYLEN
           PERFORM DP-FIND
           IF DP-CHILD > 0
              CALL "JSON-TYPE" USING DP-CHILD DP-TYPE
              IF DP-TYPE = 1
                 MOVE DP-CHILD TO DP-CHILD2
                 MOVE "write" TO DP-KEY
                 MOVE 5 TO DP-KEYLEN
                 CALL "JSON-FIND" USING DP-CHILD2 DP-KEY DP-KEYLEN
                   DP-ITEM
                 IF DP-ITEM > 0
                    CALL "JSON-ARRAY-COUNT" USING DP-ITEM DP-CNT
                    IF DP-CNT > 0
                       MOVE 1 TO DP-WRITES
                    END-IF
                 END-IF
              END-IF
           END-IF
           MOVE "limits" TO DP-KEY
           MOVE 6 TO DP-KEYLEN
           PERFORM DP-FIND
           IF DP-CHILD > 0
              CALL "JSON-TYPE" USING DP-CHILD DP-TYPE
              IF DP-TYPE = 1
                 MOVE DP-CHILD TO DP-CHILD2
                 MOVE "max_requests" TO DP-KEY
                 MOVE 12 TO DP-KEYLEN
                 CALL "JSON-FIND" USING DP-CHILD2 DP-KEY DP-KEYLEN
                   DP-ITEM
                 IF DP-ITEM > 0
                    CALL "JSON-GET-INT" USING DP-ITEM DP-VAL DP-OK
                    IF DP-OK = 1
                       MOVE DP-VAL TO DP-LIM-REQ
                    END-IF
                 END-IF
                 MOVE "max_subagent_requests" TO DP-KEY
                 MOVE 21 TO DP-KEYLEN
                 CALL "JSON-FIND" USING DP-CHILD2 DP-KEY DP-KEYLEN
                   DP-ITEM
                 IF DP-ITEM > 0
                    CALL "JSON-GET-INT" USING DP-ITEM DP-VAL DP-OK
                    IF DP-OK = 1
                       MOVE DP-VAL TO DP-LIM-SUBREQ
                    END-IF
                 END-IF
              END-IF
           END-IF
           MOVE "delegation" TO DP-KEY
           MOVE 10 TO DP-KEYLEN
           PERFORM DP-FIND
           IF DP-CHILD > 0
              CALL "JSON-TYPE" USING DP-CHILD DP-TYPE
              IF DP-TYPE = 3
                 CALL "JSON-GET-STRING" USING DP-CHILD DP-STR
                   1048576 DP-STRLEN DP-JERR
                 IF DP-JERR = SPACES AND DP-STRLEN <= 32
                    MOVE 1 TO DP-DELEG-PRESENT
                    MOVE DP-STRLEN TO DP-DELEG-LEN
                    IF DP-STRLEN > 0
                       MOVE DP-STR(1:DP-STRLEN)
                         TO DP-DELEG(1:DP-STRLEN)
                    END-IF
                 END-IF
              END-IF
           END-IF.

       DP-FIND.
           CALL "JSON-FIND" USING DP-ROOT DP-KEY DP-KEYLEN DP-CHILD
           EXIT.

       DP-PARSE-OFFERS.
           CALL "JSON-ARRAY-COUNT" USING DP-CHILD DP-CNT
           MOVE DP-CHILD TO DP-ARRAY-NODE
           IF DP-CNT > 64
              MOVE 64 TO DP-CNT
           END-IF
           PERFORM VARYING DP-I FROM 1 BY 1 UNTIL DP-I > DP-CNT
              CALL "JSON-ARRAY-AT" USING DP-ARRAY-NODE DP-I DP-ITEM
              MOVE DP-ITEM TO DP-CHILD2
              MOVE "route" TO DP-KEY
              MOVE 5 TO DP-KEYLEN
              CALL "JSON-FIND" USING DP-CHILD2 DP-KEY DP-KEYLEN
                DP-CHILD
              IF DP-CHILD > 0
                 CALL "JSON-GET-STRING" USING DP-CHILD DP-STR
                   1048576 DP-STRLEN DP-JERR
                 IF DP-JERR = SPACES AND DP-STRLEN <= 256
                    ADD 1 TO DP-OFFER-COUNT
                    MOVE DP-STRLEN
                      TO DP-OF-ROUTELEN(DP-OFFER-COUNT)
                    IF DP-STRLEN > 0
                       MOVE DP-STR(1:DP-STRLEN)
                         TO DP-OF-ROUTE(DP-OFFER-COUNT)
                           (1:DP-STRLEN)
                    END-IF
                 END-IF
              END-IF
              MOVE "words" TO DP-KEY
              MOVE 5 TO DP-KEYLEN
              CALL "JSON-FIND" USING DP-CHILD2 DP-KEY DP-KEYLEN
                DP-CHILD
              IF DP-CHILD > 0
                 CALL "JSON-GET-STRING" USING DP-CHILD DP-STR
                   1048576 DP-STRLEN DP-JERR
                 IF DP-JERR = SPACES AND DP-STRLEN <= 4096
                    MOVE DP-STRLEN
                      TO DP-OF-WORDSLEN(DP-OFFER-COUNT)
                    IF DP-STRLEN > 0
                       MOVE DP-STR(1:DP-STRLEN)
                         TO DP-OF-WORDS(DP-OFFER-COUNT)
                           (1:DP-STRLEN)
                    END-IF
                 END-IF
              END-IF
           END-PERFORM.

       DP-PARSE-SPECS.
           CALL "JSON-ARRAY-COUNT" USING DP-CHILD DP-CNT
           MOVE DP-CHILD TO DP-ARRAY-NODE
           IF DP-CNT > 64
              MOVE 64 TO DP-CNT
           END-IF
           PERFORM VARYING DP-I FROM 1 BY 1 UNTIL DP-I > DP-CNT
              CALL "JSON-ARRAY-AT" USING DP-ARRAY-NODE DP-I DP-ITEM
              MOVE DP-ITEM TO DP-CHILD2
              MOVE "role" TO DP-KEY
              MOVE 4 TO DP-KEYLEN
              CALL "JSON-FIND" USING DP-CHILD2 DP-KEY DP-KEYLEN
                DP-CHILD
              IF DP-CHILD > 0
                 CALL "JSON-GET-STRING" USING DP-CHILD DP-STR
                   1048576 DP-STRLEN DP-JERR
                 IF DP-JERR = SPACES AND DP-STRLEN <= 256
                    ADD 1 TO DP-SPEC-COUNT
                    MOVE DP-STRLEN
                      TO DP-SP-ROLELEN(DP-SPEC-COUNT)
                    IF DP-STRLEN > 0
                       MOVE DP-STR(1:DP-STRLEN)
                         TO DP-SP-ROLE(DP-SPEC-COUNT)
                           (1:DP-STRLEN)
                    END-IF
                 END-IF
              END-IF
              MOVE "summary" TO DP-KEY
              MOVE 7 TO DP-KEYLEN
              CALL "JSON-FIND" USING DP-CHILD2 DP-KEY DP-KEYLEN
                DP-CHILD
              IF DP-CHILD > 0
                 CALL "JSON-GET-STRING" USING DP-CHILD DP-STR
                   1048576 DP-STRLEN DP-JERR
                 IF DP-JERR = SPACES AND DP-STRLEN <= 8192
                    MOVE DP-STRLEN
                      TO DP-SP-SUMMARYLEN(DP-SPEC-COUNT)
                    IF DP-STRLEN > 0
                       MOVE DP-STR(1:DP-STRLEN)
                         TO DP-SP-SUMMARY(DP-SPEC-COUNT)
                           (1:DP-STRLEN)
                    END-IF
                 END-IF
              END-IF
           END-PERFORM.

       DP-BUILD-SCHEMA.
           PERFORM DP-OUT-RESET
           MOVE '{"function":{"description":' TO DP-LIT
           PERFORM DP-OUT-LIT
           PERFORM DP-BUILD-DESCRIPTION
           IF DP-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE DP-DESC(1:DP-DESCLEN) TO DP-STR(1:DP-DESCLEN)
           MOVE DP-DESCLEN TO DP-STRLEN
           PERFORM DP-OUT-STR
           MOVE ',"name":"delegate","parameters":' TO DP-LIT
           PERFORM DP-OUT-LIT
           MOVE '{"additionalProperties":false,"properties":' TO DP-LIT
           PERFORM DP-OUT-LIT
           MOVE '{"subagents":' TO DP-LIT
           PERFORM DP-OUT-LIT
           MOVE '{"items":' TO DP-LIT
           PERFORM DP-OUT-LIT
           MOVE '{"additionalProperties":false,"properties":{' TO DP-LIT
           PERFORM DP-OUT-LIT
           MOVE 0 TO DP-COMMA
           IF DP-WRITES = 1
              PERFORM DP-EMIT-PROP-CHANGES
           END-IF
           PERFORM DP-EMIT-PROP-EFFORT
           IF DP-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM DP-EMIT-PROP-GIVE
           IF DP-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM DP-EMIT-PROP-MODEL
           IF DP-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM DP-EMIT-PROP-NAME
           IF DP-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF DP-HAS-SPECIALISTS = 1
              PERFORM DP-EMIT-PROP-ROLE
              IF DP-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
           END-IF
           PERFORM DP-EMIT-PROP-TASK
           IF DP-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE '},"required":["name","task"' TO DP-LIT
           PERFORM DP-OUT-LIT
           IF DP-HAS-MODEL = 1
              MOVE ',"model"' TO DP-LIT
              PERFORM DP-OUT-LIT
           END-IF
           MOVE SPACES TO DP-LIT
           STRING '],"type":"object"},"maxItems":8,"minItems":1,'
             DELIMITED BY SIZE INTO DP-LIT
           END-STRING
           PERFORM DP-OUT-LIT
           MOVE '"type":"array"}},"required":["subagents"],' TO DP-LIT
           PERFORM DP-OUT-LIT
           MOVE '"type":"object"}},"type":"function"}' TO DP-LIT
           PERFORM DP-OUT-LIT.

       DP-BUILD-DESCRIPTION.
           MOVE SPACES TO DP-DESC
           MOVE 0 TO DP-DESCLEN
           MOVE SPACES TO DP-LIT
           MOVE 1 TO DP-PTR
           STRING "Run up to 8 subagents in parallel and wait for all "
             "of their answers. Each subagent is " DELIMITED BY SIZE
             INTO DP-LIT WITH POINTER DP-PTR
           END-STRING
           COMPUTE DP-LITLEN = DP-PTR - 1
           PERFORM DP-DESC-APPEND-LIT
           MOVE 8 TO DP-CONST-ID
           PERFORM DP-DESC-APPEND-CONST
           MOVE SPACES TO DP-LIT
           MOVE 1 TO DP-PTR
           STRING " Subagents can make mistakes: verify important "
             "claims, and count answers derived from the same source "
             "as one. All subagents in this turn share "
             DELIMITED BY SIZE INTO DP-LIT WITH POINTER DP-PTR
           END-STRING
           COMPUTE DP-LITLEN = DP-PTR - 1
           PERFORM DP-DESC-APPEND-LIT
           MOVE DP-LIM-SUBREQ TO DP-FMT-VAL
           PERFORM DP-FMT-NUM
           MOVE SPACES TO DP-LIT
           MOVE 1 TO DP-PTR
           STRING DP-FMT-S(1:DP-FMT-SLEN)
             " model requests equally, up to "
             DELIMITED BY SIZE INTO DP-LIT WITH POINTER DP-PTR
           END-STRING
           COMPUTE DP-LITLEN = DP-PTR - 1
           PERFORM DP-DESC-APPEND-LIT
           MOVE DP-LIM-REQ TO DP-FMT-VAL
           PERFORM DP-FMT-NUM
           MOVE SPACES TO DP-LIT
           MOVE 1 TO DP-PTR
           STRING DP-FMT-S(1:DP-FMT-SLEN)
             " each, so scope tasks accordingly."
             DELIMITED BY SIZE INTO DP-LIT WITH POINTER DP-PTR
           END-STRING
           COMPUTE DP-LITLEN = DP-PTR - 1
           PERFORM DP-DESC-APPEND-LIT
           IF DP-DELEG-PRESENT = 1
              MOVE " " TO DP-LIT
              MOVE 1 TO DP-LITLEN
              PERFORM DP-DESC-APPEND-LIT
              EVALUATE DP-DELEG(1:DP-DELEG-LEN)
                 WHEN "manual"
                    MOVE 9 TO DP-CONST-ID
                 WHEN "selective"
                    MOVE 10 TO DP-CONST-ID
                 WHEN "balanced"
                    MOVE 11 TO DP-CONST-ID
                 WHEN "aggressive"
                    MOVE 12 TO DP-CONST-ID
                 WHEN OTHER
                    MOVE 0 TO DP-CONST-ID
              END-EVALUATE
              IF DP-CONST-ID > 0
                 PERFORM DP-DESC-APPEND-CONST
              END-IF
           END-IF.

       DP-DESC-APPEND-CONST.
           MOVE SPACES TO DP-TMP
           MOVE 0 TO DP-CONST-LEN
           CALL "sp_delegate_text" USING DP-CONST-ID DP-TMP 65536
             DP-CONST-LEN RETURNING DP-RC
           IF DP-RC NOT = 0
              MOVE 1 TO DP-FAIL
              MOVE "delegate prompt table error" TO DP-ERR
              EXIT PARAGRAPH
           END-IF
           IF DP-DESCLEN + DP-CONST-LEN <= 65536
              MOVE DP-TMP(1:DP-CONST-LEN)
                TO DP-DESC(DP-DESCLEN + 1:DP-CONST-LEN)
              ADD DP-CONST-LEN TO DP-DESCLEN
           ELSE
              MOVE 1 TO DP-FAIL
              MOVE "resource_limit: delegate description too large"
                TO DP-ERR
           END-IF.

       DP-DESC-APPEND-LIT.
           IF DP-DESCLEN + DP-LITLEN <= 65536
              IF DP-LITLEN > 0
                 MOVE DP-LIT(1:DP-LITLEN)
                   TO DP-DESC(DP-DESCLEN + 1:DP-LITLEN)
                 ADD DP-LITLEN TO DP-DESCLEN
              END-IF
           ELSE
              MOVE 1 TO DP-FAIL
              MOVE "resource_limit: delegate description too large"
                TO DP-ERR
           END-IF.

       DP-PROP-COMMA.
           IF DP-COMMA = 1
              MOVE "," TO DP-LIT
              PERFORM DP-OUT-LIT
           END-IF
           MOVE 1 TO DP-COMMA.

       DP-EMIT-CONST-STR.
           MOVE SPACES TO DP-TMP
           MOVE 0 TO DP-CONST-LEN
           CALL "sp_delegate_text" USING DP-CONST-ID DP-TMP 65536
             DP-CONST-LEN RETURNING DP-RC
           IF DP-RC NOT = 0
              MOVE 1 TO DP-FAIL
              MOVE "delegate prompt table error" TO DP-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE DP-TMP(1:DP-CONST-LEN) TO DP-STR(1:DP-CONST-LEN)
           MOVE DP-CONST-LEN TO DP-STRLEN
           PERFORM DP-OUT-STR.

       DP-EMIT-PROP-CHANGES.
           PERFORM DP-PROP-COMMA
           MOVE '"changes":{"description":' TO DP-LIT
           PERFORM DP-OUT-LIT
           MOVE 7 TO DP-CONST-ID
           PERFORM DP-EMIT-CONST-STR
           MOVE ',"type":"boolean"}' TO DP-LIT
           PERFORM DP-OUT-LIT.

       DP-EMIT-PROP-EFFORT.
           PERFORM DP-PROP-COMMA
           MOVE '"effort":{"description":' TO DP-LIT
           PERFORM DP-OUT-LIT
           MOVE 5 TO DP-CONST-ID
           PERFORM DP-EMIT-CONST-STR
           MOVE ',"type":"string"}' TO DP-LIT
           PERFORM DP-OUT-LIT.

       DP-EMIT-PROP-GIVE.
           PERFORM DP-PROP-COMMA
           MOVE '"give":{"description":' TO DP-LIT
           PERFORM DP-OUT-LIT
           MOVE 6 TO DP-CONST-ID
           PERFORM DP-EMIT-CONST-STR
           MOVE ',"items":{"type":"string"},"type":"array"}' TO DP-LIT
           PERFORM DP-OUT-LIT.

       DP-EMIT-PROP-NAME.
           PERFORM DP-PROP-COMMA
           MOVE '"name":{"description":' TO DP-LIT
           PERFORM DP-OUT-LIT
           MOVE 1 TO DP-CONST-ID
           PERFORM DP-EMIT-CONST-STR
           MOVE ',"type":"string"}' TO DP-LIT
           PERFORM DP-OUT-LIT.

       DP-EMIT-PROP-TASK.
           PERFORM DP-PROP-COMMA
           MOVE '"task":{"description":' TO DP-LIT
           PERFORM DP-OUT-LIT
           MOVE 2 TO DP-CONST-ID
           PERFORM DP-EMIT-CONST-STR
           MOVE ',"type":"string"}' TO DP-LIT
           PERFORM DP-OUT-LIT.

       DP-EMIT-PROP-MODEL.
           PERFORM DP-PROP-COMMA
           MOVE '"model":{"description":' TO DP-LIT
           PERFORM DP-OUT-LIT
           MOVE SPACES TO DP-TMP
           MOVE 0 TO DP-TMPLEN
           MOVE 3 TO DP-CONST-ID
           PERFORM DP-TMP-APPEND-CONST
           PERFORM VARYING DP-I FROM 1 BY 1
              UNTIL DP-I > DP-OFFER-COUNT
              IF DP-I > 1
                 MOVE ". " TO DP-LIT
                 MOVE 2 TO DP-LITLEN
                 PERFORM DP-TMP-APPEND-LIT
              END-IF
              MOVE SPACES TO DP-LIT
              MOVE 1 TO DP-PTR
              STRING DP-OF-ROUTE(DP-I)(1:DP-OF-ROUTELEN(DP-I))
                ": " DELIMITED BY SIZE
                INTO DP-LIT WITH POINTER DP-PTR
              END-STRING
              COMPUTE DP-LITLEN = DP-PTR - 1
              PERFORM DP-TMP-APPEND-LIT
              IF DP-OF-WORDSLEN(DP-I) > 16384
                 MOVE 1 TO DP-FAIL
                 MOVE "resource_limit: delegate description too large"
                   TO DP-ERR
                 EXIT PARAGRAPH
              END-IF
              MOVE SPACES TO DP-LIT
              IF DP-OF-WORDSLEN(DP-I) > 0
                 MOVE DP-OF-WORDS(DP-I)(1:DP-OF-WORDSLEN(DP-I))
                   TO DP-LIT(1:DP-OF-WORDSLEN(DP-I))
              END-IF
              MOVE DP-OF-WORDSLEN(DP-I) TO DP-LITLEN
              PERFORM DP-TMP-APPEND-LIT
              IF DP-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
           END-PERFORM
           IF DP-TMPLEN > 0
              MOVE DP-TMP(1:DP-TMPLEN) TO DP-STR(1:DP-TMPLEN)
           END-IF
           MOVE DP-TMPLEN TO DP-STRLEN
           PERFORM DP-OUT-STR
           MOVE ',"enum":[' TO DP-LIT
           PERFORM DP-OUT-LIT
           PERFORM VARYING DP-I FROM 1 BY 1
              UNTIL DP-I > DP-OFFER-COUNT
              IF DP-I > 1
                 MOVE "," TO DP-LIT
                 PERFORM DP-OUT-LIT
              END-IF
              MOVE SPACES TO DP-STR
              MOVE DP-OF-ROUTELEN(DP-I) TO DP-STRLEN
              IF DP-OF-ROUTELEN(DP-I) > 0
                 MOVE DP-OF-ROUTE(DP-I)(1:DP-OF-ROUTELEN(DP-I))
                   TO DP-STR(1:DP-OF-ROUTELEN(DP-I))
              END-IF
              PERFORM DP-OUT-STR
           END-PERFORM
           MOVE '],"type":"string"}' TO DP-LIT
           PERFORM DP-OUT-LIT.

       DP-EMIT-PROP-ROLE.
           PERFORM DP-PROP-COMMA
           MOVE '"role":{"description":' TO DP-LIT
           PERFORM DP-OUT-LIT
           MOVE SPACES TO DP-TMP
           MOVE 0 TO DP-TMPLEN
           MOVE 4 TO DP-CONST-ID
           PERFORM DP-TMP-APPEND-CONST
           PERFORM VARYING DP-I FROM 1 BY 1
              UNTIL DP-I > DP-SPEC-COUNT
              IF DP-I > 1
                 MOVE ". " TO DP-LIT
                 MOVE 2 TO DP-LITLEN
                 PERFORM DP-TMP-APPEND-LIT
              END-IF
              MOVE SPACES TO DP-LIT
              MOVE 1 TO DP-PTR
              STRING DP-SP-ROLE(DP-I)(1:DP-SP-ROLELEN(DP-I))
                ": " DELIMITED BY SIZE
                INTO DP-LIT WITH POINTER DP-PTR
              END-STRING
              COMPUTE DP-LITLEN = DP-PTR - 1
              PERFORM DP-TMP-APPEND-LIT
              IF DP-SP-SUMMARYLEN(DP-I) > 16384
                 MOVE 1 TO DP-FAIL
                 MOVE "resource_limit: delegate description too large"
                   TO DP-ERR
                 EXIT PARAGRAPH
              END-IF
              MOVE SPACES TO DP-LIT
              IF DP-SP-SUMMARYLEN(DP-I) > 0
                 MOVE DP-SP-SUMMARY(DP-I)
                   (1:DP-SP-SUMMARYLEN(DP-I))
                   TO DP-LIT(1:DP-SP-SUMMARYLEN(DP-I))
              END-IF
              MOVE DP-SP-SUMMARYLEN(DP-I) TO DP-LITLEN
              PERFORM DP-TMP-APPEND-LIT
              IF DP-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
           END-PERFORM
           IF DP-TMPLEN > 0
              MOVE DP-TMP(1:DP-TMPLEN) TO DP-STR(1:DP-TMPLEN)
           END-IF
           MOVE DP-TMPLEN TO DP-STRLEN
           PERFORM DP-OUT-STR
           MOVE ',"enum":[' TO DP-LIT
           PERFORM DP-OUT-LIT
           PERFORM VARYING DP-I FROM 1 BY 1
              UNTIL DP-I > DP-SPEC-COUNT
              IF DP-I > 1
                 MOVE "," TO DP-LIT
                 PERFORM DP-OUT-LIT
              END-IF
              MOVE SPACES TO DP-STR
              MOVE DP-SP-ROLELEN(DP-I) TO DP-STRLEN
              IF DP-SP-ROLELEN(DP-I) > 0
                 MOVE DP-SP-ROLE(DP-I)(1:DP-SP-ROLELEN(DP-I))
                   TO DP-STR(1:DP-SP-ROLELEN(DP-I))
              END-IF
              PERFORM DP-OUT-STR
           END-PERFORM
           MOVE '],"type":"string"}' TO DP-LIT
           PERFORM DP-OUT-LIT.

       DP-TMP-APPEND-CONST.
           MOVE SPACES TO DP-LIT
           MOVE 0 TO DP-CONST-LEN
           CALL "sp_delegate_text" USING DP-CONST-ID DP-LIT 2048
             DP-CONST-LEN RETURNING DP-RC
           IF DP-RC NOT = 0
              MOVE 1 TO DP-FAIL
              MOVE "delegate prompt table error" TO DP-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE DP-CONST-LEN TO DP-LITLEN
           PERFORM DP-TMP-APPEND-LIT.

       DP-TMP-APPEND-LIT.
           IF DP-TMPLEN + DP-LITLEN <= 65536
              IF DP-LITLEN > 0
                 MOVE DP-LIT(1:DP-LITLEN)
                   TO DP-TMP(DP-TMPLEN + 1:DP-LITLEN)
                 ADD DP-LITLEN TO DP-TMPLEN
              END-IF
           ELSE
              MOVE 1 TO DP-FAIL
              MOVE "resource_limit: delegate description too large"
                TO DP-ERR
           END-IF.

       DP-OUT-RESET.
           MOVE 0 TO DP-OUTLEN
           MOVE SPACES TO DP-OUT.

       DP-OUT-RAW.
           IF DP-OUTLEN + DP-STRLEN > DP-OUTMAX
              MOVE 1 TO DP-FAIL
              MOVE "resource_limit: delegate schema too large"
                TO DP-ERR
              EXIT PARAGRAPH
           END-IF
           IF DP-STRLEN > 0
              MOVE DP-STR(1:DP-STRLEN)
                TO DP-OUT(DP-OUTLEN + 1:DP-STRLEN)
              ADD DP-STRLEN TO DP-OUTLEN
           END-IF.

       DP-OUT-LIT.
           MOVE 0 TO DP-LITLEN
           PERFORM VARYING DP-OUT-J FROM 2048 BY -1
              UNTIL DP-OUT-J < 1
              IF DP-LIT(DP-OUT-J:1) NOT = SPACE
                 MOVE DP-OUT-J TO DP-LITLEN
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF DP-LITLEN = 0
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO DP-STR
           MOVE DP-LIT(1:DP-LITLEN) TO DP-STR(1:DP-LITLEN)
           MOVE DP-LITLEN TO DP-STRLEN
           PERFORM DP-OUT-RAW.

       DP-OUT-STR.
           CALL "JSON-ESCAPE" USING DP-STR DP-STRLEN DP-ESC
             DP-ESC-MAX DP-ESCLEN DP-JERR
           IF DP-JERR NOT = SPACES
              MOVE 1 TO DP-FAIL
              MOVE "resource_limit: delegate schema too large"
                TO DP-ERR
              EXIT PARAGRAPH
           END-IF
           IF DP-OUTLEN + DP-ESCLEN + 2 > DP-OUTMAX
              MOVE 1 TO DP-FAIL
              MOVE "resource_limit: delegate schema too large"
                TO DP-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE '"' TO DP-OUT(DP-OUTLEN + 1:1)
           ADD 1 TO DP-OUTLEN
           IF DP-ESCLEN > 0
              MOVE DP-ESC(1:DP-ESCLEN)
                TO DP-OUT(DP-OUTLEN + 1:DP-ESCLEN)
              ADD DP-ESCLEN TO DP-OUTLEN
           END-IF
           MOVE '"' TO DP-OUT(DP-OUTLEN + 1:1)
           ADD 1 TO DP-OUTLEN.

       DP-FMT-NUM.
           MOVE DP-FMT-VAL TO DP-FMT-D
           MOVE DP-FMT-D TO DP-FMT-X
           MOVE SPACES TO DP-FMT-S
           MOVE 0 TO DP-FMT-SLEN DP-FN
           PERFORM VARYING DP-FJ FROM 1 BY 1 UNTIL DP-FJ > 18
              IF DP-FN = 0
                 IF DP-FMT-X(DP-FJ:1) NOT = SPACE
                    ADD 1 TO DP-FN
                    MOVE DP-FMT-X(DP-FJ:1)
                      TO DP-FMT-S(DP-FN:1)
                 END-IF
              ELSE
                 ADD 1 TO DP-FN
                 MOVE DP-FMT-X(DP-FJ:1) TO DP-FMT-S(DP-FN:1)
              END-IF
           END-PERFORM
           IF DP-FN = 0
              MOVE "0" TO DP-FMT-S(1:1)
              MOVE 1 TO DP-FN
           END-IF
           MOVE DP-FN TO DP-FMT-SLEN.
       END PROGRAM LEAD-POLICY.
