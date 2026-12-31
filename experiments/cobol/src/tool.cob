       IDENTIFICATION DIVISION.
       PROGRAM-ID. TOOL.
      * COBOL equivalents of View::tool_schema and engine::run_exec for
      * the exec tool. Rust is the behavioral authority.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 T-APP PIC X(2097152).
       01 T-APP-PTR PIC S9(9) COMP-5.
       01 T-APP-MAX PIC S9(9) COMP-5 VALUE 2097152.
       01 T-NEWPTR PIC S9(9) COMP-5.
       01 T-SMALL PIC X(65536).
       01 T-SMALLLEN PIC S9(9) COMP-5.
       01 T-ESC PIC X(2097152).
       01 T-ESCMAX PIC S9(9) COMP-5 VALUE 2097152.
       01 T-ESCLEN PIC S9(9) COMP-5.
       01 T-ERRESC PIC X(65536).
       01 T-ERRESCMAX PIC S9(9) COMP-5 VALUE 65536.
       01 T-ERRESCLEN PIC S9(9) COMP-5.
       01 T-UTF8 PIC X(1048576).
       01 T-UTF8MAX PIC S9(9) COMP-5 VALUE 1048576.
       01 T-UTF8LEN PIC S9(9) COMP-5.
       01 T-ROOT PIC S9(9) COMP-5.
       01 T-CHILD PIC S9(9) COMP-5.
       01 T-ITEM PIC S9(9) COMP-5.
       01 T-TYPE PIC S9(9) COMP-5.
       01 T-CNT PIC S9(9) COMP-5.
       01 T-OK PIC S9(9) COMP-5.
       01 T-VAL PIC S9(18) COMP-5.
       01 T-I PIC S9(9) COMP-5.
       01 T-J PIC S9(9) COMP-5.
       01 T-FAIL PIC S9(4) COMP-5.
       01 T-KEY PIC X(256).
       01 T-KEYLEN PIC S9(9) COMP-5.
       01 T-JERR PIC X(32).
       01 T-JERR2 PIC X(32).
       01 T-JERRPOS PIC S9(9) COMP-5.
       01 T-R-COUNT PIC S9(9) COMP-5.
       01 T-R-PATH.
          05 T-R OCCURS 32.
             10 T-R-PATH-TEXT PIC X(4096).
             10 T-R-LEN PIC S9(9) COMP-5.
       01 T-W-COUNT PIC S9(9) COMP-5.
       01 T-W-PATH.
          05 T-W OCCURS 32.
             10 T-W-PATH-TEXT PIC X(4096).
             10 T-W-LEN PIC S9(9) COMP-5.
       01 T-TIMEOUT PIC S9(18) COMP-5.
       01 T-MAXOUT PIC S9(18) COMP-5.
       01 T-DESCLEN PIC S9(9) COMP-5.
       01 T-NUM-D PIC Z(17)9.
       01 T-NUM-X PIC X(18).
       01 T-NUM-S PIC X(32).
       01 T-NUMLEN PIC S9(9) COMP-5.
       01 T-NUMVAL PIC S9(18) COMP-5.
       01 T-NEG PIC S9(4) COMP-5.
       01 T-STARTED PIC S9(4) COMP-5.
       01 T-CMD PIC X(1048576).
       01 T-CMDLEN PIC S9(9) COMP-5.
       01 T-CMD-NODE PIC S9(9) COMP-5.
       01 T-DETAIL PIC X(512).
       01 T-DETAILLEN PIC S9(9) COMP-5.
       01 T-DETAIL-PTR PIC S9(9) COMP-5.
       01 T-ERRMSG PIC X(8192).
       01 T-ERRMSGLEN PIC S9(9) COMP-5.
       01 T-ERRPTR PIC S9(9) COMP-5.
       01 T-REFUSE-RAN PIC S9(4) COMP-5.
       01 T-SB-ENDKIND PIC S9(4) COMP-5.
       01 T-SB-ENDVAL PIC S9(9) COMP-5.
       01 T-SB-OUT PIC X(1048576).
       01 T-SB-OUTMAX PIC S9(9) COMP-5 VALUE 1048576.
       01 T-SB-OUTLEN PIC S9(9) COMP-5.
       01 T-SB-OMITTED PIC S9(18) COMP-5.
       01 T-SB-ERR PIC X(512).
       01 T-SB-ERRLEN PIC S9(9) COMP-5.
       01 T-SB-LEFT PIC X(512).
       01 T-LEFTLEN PIC S9(9) COMP-5.
       01 T-SB-KEPT PIC X(4096).
       01 T-SB-KEPTLEN PIC S9(9) COMP-5.
       01 T-SB-USED-PRESENT PIC S9(4) COMP-5.
       01 T-SB-USER-US PIC S9(18) COMP-5.
       01 T-SB-SYSTEM-US PIC S9(18) COMP-5.
       01 T-SB-PEAK-RSS PIC S9(18) COMP-5.
       01 T-SB-RSS-PRESENT PIC S9(4) COMP-5.
       01 T-START-MS PIC S9(18) COMP-5.
       01 T-END-MS PIC S9(18) COMP-5.
       01 T-CANCEL PIC S9(4) COMP-5.
       01 T-LEAD-LOST PIC S9(4) COMP-5.
       01 T-RUNERR-PRESENT PIC S9(4) COMP-5.
       01 T-RUN-ERR PIC X(8192).
       01 T-RUN-ERRLEN PIC S9(9) COMP-5.
       01 T-RUN-ERRPTR PIC S9(9) COMP-5.
       01 T-TROUBLE PIC X(8192).
       01 T-TROUBLELEN PIC S9(9) COMP-5.
       01 T-FINAL-ERR PIC X(8192).
       01 T-FINAL-ERRLEN PIC S9(9) COMP-5.
       01 T-U-I PIC S9(9) COMP-5.
       01 T-U-CH PIC X.
       01 T-U-CH2 PIC X.
       01 T-U-CH3 PIC X.
       01 T-U-CH4 PIC X.
       01 T-U-ORD PIC S9(9) COMP-5.
       01 T-U-ORD2 PIC S9(9) COMP-5.
       01 T-U-ORD3 PIC S9(9) COMP-5.
       01 T-U-ORD4 PIC S9(9) COMP-5.
       01 T-U-LO PIC S9(9) COMP-5.
       01 T-U-HI PIC S9(9) COMP-5.
       01 T-PUTLEN PIC S9(9) COMP-5.
       01 T-APPLEN PIC S9(9) COMP-5.
        LINKAGE SECTION.
       01 L-VIEW PIC X(4194304).
       01 L-VIEWLEN PIC S9(9) COMP-5.
       01 L-REQUESTS PIC S9(9) COMP-5.
       01 L-OUT PIC X(1048576).
       01 L-OUTMAX PIC S9(9) COMP-5.
       01 L-OUTLEN PIC S9(9) COMP-5.
       01 L-ERR PIC X(512).
       01 L-ARGS PIC X(4194304).
       01 L-ARGLEN PIC S9(9) COMP-5.
       01 L-LIMIT-MS PIC S9(18) COMP-5.
       01 L-RAN PIC S9(4) COMP-5.
       01 L-ERR-PRESENT PIC S9(4) COMP-5.
       01 L-ERRMSG PIC X(8192).
       01 L-ERRMSGLEN PIC S9(9) COMP-5.
       01 L-CONTENT PIC X(2097152).
       01 L-CONTENTMAX PIC S9(9) COMP-5.
       01 L-CONTENTLEN PIC S9(9) COMP-5.
       01 L-USED-PRESENT PIC S9(4) COMP-5.
       01 L-USER-US PIC S9(18) COMP-5.
       01 L-SYSTEM-US PIC S9(18) COMP-5.
       01 L-PEAK-RSS PIC S9(18) COMP-5.
       01 L-RSS-PRESENT PIC S9(4) COMP-5.
       01 L-DURATION-MS PIC S9(18) COMP-5.
       01 L-OUT-PRESENT PIC S9(4) COMP-5.
       01 L-OUTPUT PIC X(1048576).
       01 L-OUTPUTLEN PIC S9(9) COMP-5.
       01 L-OMITTED PIC S9(18) COMP-5.
       01 L-ENDKIND PIC S9(4) COMP-5.
       01 L-ENDVAL PIC S9(9) COMP-5.
       01 L-FAILMSG PIC X(8192).
       01 L-FAILMSGLEN PIC S9(9) COMP-5.
       PROCEDURE DIVISION.
       ENTRY "TOOL-SCHEMA" USING L-VIEW L-VIEWLEN L-REQUESTS L-OUT
             L-OUTMAX L-OUTLEN L-ERR.
           MOVE SPACES TO L-ERR
           MOVE 0 TO L-OUTLEN T-FAIL T-R-COUNT T-W-COUNT
           MOVE 16384 TO T-MAXOUT
           MOVE 60 TO T-TIMEOUT
           CALL "JSON-PARSE" USING L-VIEW L-VIEWLEN T-ROOT T-JERR
             T-JERRPOS
           IF T-ROOT = 0
              MOVE SPACES TO L-ERR
              STRING
                "invalid view JSON: " FUNCTION TRIM(T-JERR)
                DELIMITED BY SIZE INTO L-ERR
              END-STRING
              GOBACK
           END-IF
           CALL "JSON-TYPE" USING T-ROOT T-TYPE
           IF T-TYPE NOT = 1
              MOVE "invalid view JSON: expected an object" TO L-ERR
              GOBACK
           END-IF
           CALL "JSON-OBJECT-COUNT" USING T-ROOT T-CNT
           PERFORM VARYING T-I FROM 1 BY 1 UNTIL T-I > T-CNT
              CALL "JSON-OBJECT-AT" USING T-ROOT T-I T-CHILD
              CALL "JSON-GET-KEY" USING T-CHILD T-KEY 256 T-KEYLEN
                T-JERR2
              EVALUATE TRUE
                 WHEN T-KEYLEN = 4 AND T-KEY(1:4) = "read"
                    CONTINUE
                 WHEN T-KEYLEN = 5 AND T-KEY(1:5) = "write"
                    CONTINUE
                 WHEN T-KEYLEN = 15 AND
                      T-KEY(1:15) = "timeout_seconds"
                    CONTINUE
                 WHEN T-KEYLEN = 16 AND
                      T-KEY(1:16) = "max_output_bytes"
                    CONTINUE
                 WHEN OTHER
                    MOVE SPACES TO L-ERR
                    STRING
                      "invalid view JSON: unknown field "
                      FUNCTION TRIM(T-KEY)
                      DELIMITED BY SIZE INTO L-ERR
                    END-STRING
                    GOBACK
              END-EVALUATE
           END-PERFORM
           MOVE "read" TO T-KEY
           MOVE 4 TO T-KEYLEN
           CALL "JSON-FIND" USING T-ROOT T-KEY T-KEYLEN T-CHILD
           IF T-CHILD = 0
              MOVE "invalid view JSON: missing field read" TO L-ERR
              GOBACK
           END-IF
           CALL "JSON-TYPE" USING T-CHILD T-TYPE
           IF T-TYPE NOT = 2
              MOVE "invalid view JSON: read must be an array" TO L-ERR
              GOBACK
           END-IF
           CALL "JSON-ARRAY-COUNT" USING T-CHILD T-CNT
           IF T-CNT < 1
              MOVE "invalid view JSON: read must not be empty" TO L-ERR
              GOBACK
           END-IF
           IF T-CNT > 32
              MOVE "resource_limit: view.read exceeds 32 directories"
                TO L-ERR
              GOBACK
           END-IF
           MOVE T-CNT TO T-R-COUNT
           PERFORM VARYING T-I FROM 1 BY 1 UNTIL T-I > T-CNT
              CALL "JSON-ARRAY-AT" USING T-CHILD T-I T-ITEM
              CALL "JSON-TYPE" USING T-ITEM T-TYPE
              IF T-TYPE NOT = 3
                 MOVE "invalid view JSON: read must contain strings"
                   TO L-ERR
                 GOBACK
              END-IF
              CALL "JSON-GET-STRING" USING T-ITEM T-SMALL 65536
                T-SMALLLEN T-JERR2
              IF T-JERR2 NOT = SPACES OR T-SMALLLEN > 4096
                 MOVE "invalid view JSON: path too long" TO L-ERR
                 GOBACK
              END-IF
              IF T-SMALLLEN > 0
                 MOVE T-SMALL(1:T-SMALLLEN)
                   TO T-R-PATH-TEXT(T-I)(1:T-SMALLLEN)
              END-IF
              MOVE T-SMALLLEN TO T-R-LEN(T-I)
           END-PERFORM
           MOVE "write" TO T-KEY
           MOVE 5 TO T-KEYLEN
           CALL "JSON-FIND" USING T-ROOT T-KEY T-KEYLEN T-CHILD
           IF T-CHILD > 0
              CALL "JSON-TYPE" USING T-CHILD T-TYPE
              IF T-TYPE NOT = 2
                 MOVE "invalid view JSON: write must be an array"
                   TO L-ERR
                 GOBACK
              END-IF
              CALL "JSON-ARRAY-COUNT" USING T-CHILD T-CNT
              IF T-CNT > 32
                 MOVE SPACES TO L-ERR
                 STRING
                   "resource_limit: view.write exceeds 32 directories"
                   DELIMITED BY SIZE INTO L-ERR
                 END-STRING
                 GOBACK
              END-IF
              MOVE T-CNT TO T-W-COUNT
              PERFORM VARYING T-I FROM 1 BY 1 UNTIL T-I > T-CNT
                 CALL "JSON-ARRAY-AT" USING T-CHILD T-I T-ITEM
                 CALL "JSON-TYPE" USING T-ITEM T-TYPE
                 IF T-TYPE NOT = 3
                    MOVE "invalid view JSON: write must contain strings"
                      TO L-ERR
                    GOBACK
                 END-IF
                 CALL "JSON-GET-STRING" USING T-ITEM T-SMALL 65536
                   T-SMALLLEN T-JERR2
                 IF T-JERR2 NOT = SPACES OR T-SMALLLEN > 4096
                    MOVE "invalid view JSON: path too long" TO L-ERR
                    GOBACK
                 END-IF
                 IF T-SMALLLEN > 0
                    MOVE T-SMALL(1:T-SMALLLEN)
                      TO T-W-PATH-TEXT(T-I)(1:T-SMALLLEN)
                 END-IF
                 MOVE T-SMALLLEN TO T-W-LEN(T-I)
              END-PERFORM
           END-IF
           MOVE "timeout_seconds" TO T-KEY
           MOVE 15 TO T-KEYLEN
           CALL "JSON-FIND" USING T-ROOT T-KEY T-KEYLEN T-CHILD
           IF T-CHILD > 0
              CALL "JSON-GET-INT" USING T-CHILD T-VAL T-OK
              IF T-OK NOT = 1 OR T-VAL < 0
                 MOVE SPACES TO L-ERR
                 STRING
                   "invalid view JSON: timeout_seconds must be a number"
                   DELIMITED BY SIZE INTO L-ERR
                 END-STRING
                 GOBACK
              END-IF
              MOVE T-VAL TO T-TIMEOUT
           END-IF
           MOVE "max_output_bytes" TO T-KEY
           MOVE 16 TO T-KEYLEN
           CALL "JSON-FIND" USING T-ROOT T-KEY T-KEYLEN T-CHILD
           IF T-CHILD > 0
              CALL "JSON-GET-INT" USING T-CHILD T-VAL T-OK
              IF T-OK NOT = 1 OR T-VAL < 0
                 MOVE SPACES TO L-ERR
                 STRING
                   "invalid view JSON: max_output_bytes "
                   DELIMITED BY SIZE
                   "must be a number"
                   DELIMITED BY SIZE INTO L-ERR
                 END-STRING
                 GOBACK
              END-IF
              MOVE T-VAL TO T-MAXOUT
           END-IF
           PERFORM T-BUILD-DESC
           IF T-FAIL = 1
              MOVE "resource_limit: tool schema description too large"
                TO L-ERR
              GOBACK
           END-IF
           CALL "JSON-ESCAPE" USING T-APP T-DESCLEN T-ESC T-ESCMAX
             T-ESCLEN T-JERR2
           IF T-JERR2 NOT = SPACES
              MOVE "resource_limit: tool schema too large" TO L-ERR
              GOBACK
           END-IF
           PERFORM T-APP-RESET
           STRING
             '{"function":{"description":"' DELIMITED BY SIZE
             INTO T-APP WITH POINTER T-APP-PTR
           END-STRING
           PERFORM T-APP-APPEND-ESC
           STRING
             '","name":"exec","parameters":' DELIMITED BY SIZE
             '{"additionalProperties":false,' DELIMITED BY SIZE
             '"properties":{"command":' DELIMITED BY SIZE
             '{"type":"string"}},' DELIMITED BY SIZE
             '"required":["command"],' DELIMITED BY SIZE
             '"type":"object"}},' DELIMITED BY SIZE
             '"type":"function"}' DELIMITED BY SIZE
             INTO T-APP WITH POINTER T-APP-PTR
           END-STRING
           COMPUTE T-APPLEN = T-APP-PTR - 1
           IF T-FAIL = 1 OR T-APPLEN > T-APP-MAX
              MOVE "resource_limit: tool schema too large" TO L-ERR
              GOBACK
           END-IF
           IF T-APPLEN > L-OUTMAX
              MOVE "resource_limit: tool schema too large" TO L-ERR
              GOBACK
           END-IF
           MOVE T-APP(1:T-APPLEN) TO L-OUT(1:T-APPLEN)
           MOVE T-APPLEN TO L-OUTLEN
           GOBACK.

       ENTRY "TOOL-EXEC" USING L-ARGS L-ARGLEN L-LIMIT-MS L-RAN
             L-ERR-PRESENT L-ERRMSG L-ERRMSGLEN L-CONTENT L-CONTENTMAX
             L-CONTENTLEN L-USED-PRESENT L-USER-US L-SYSTEM-US
             L-PEAK-RSS L-RSS-PRESENT L-DURATION-MS L-OUT-PRESENT
             L-OUTPUT L-OUTPUTLEN L-OMITTED L-ENDKIND L-ENDVAL
             L-FAILMSG L-FAILMSGLEN.
           MOVE SPACES TO L-ERRMSG L-FAILMSG T-ERRMSG T-RUN-ERR
           MOVE SPACES TO T-TROUBLE T-FINAL-ERR T-DETAIL
           MOVE 0 TO L-RAN L-ERR-PRESENT L-ERRMSGLEN L-CONTENTLEN
           MOVE 0 TO L-USED-PRESENT L-USER-US L-SYSTEM-US
           MOVE 0 TO L-PEAK-RSS L-RSS-PRESENT L-DURATION-MS
           MOVE 0 TO L-OUT-PRESENT L-OUTPUTLEN L-OMITTED
           MOVE 0 TO L-ENDKIND L-ENDVAL L-FAILMSGLEN
           MOVE 0 TO T-FAIL T-ERRMSGLEN T-RUN-ERRLEN
           MOVE 0 TO T-RUNERR-PRESENT T-TROUBLELEN T-FINAL-ERRLEN
           MOVE 0 TO T-CMD-NODE T-CMDLEN
           CALL "JSON-PARSE" USING L-ARGS L-ARGLEN T-ROOT T-JERR
             T-JERRPOS
           IF T-ROOT = 0
              PERFORM T-BUILD-PARSE-DETAIL
              PERFORM T-BUILD-ARGS-ERROR
              MOVE 0 TO T-REFUSE-RAN
              PERFORM T-REFUSE
              GOBACK
           END-IF
           CALL "JSON-TYPE" USING T-ROOT T-TYPE
           IF T-TYPE NOT = 1
              MOVE "invalid type: expected an object" TO T-DETAIL
              PERFORM T-TRIM-DETAIL
              PERFORM T-BUILD-ARGS-ERROR
              MOVE 0 TO T-REFUSE-RAN
              PERFORM T-REFUSE
              GOBACK
           END-IF
           CALL "JSON-OBJECT-COUNT" USING T-ROOT T-CNT
           PERFORM VARYING T-I FROM 1 BY 1 UNTIL T-I > T-CNT
              CALL "JSON-OBJECT-AT" USING T-ROOT T-I T-CHILD
              CALL "JSON-GET-KEY" USING T-CHILD T-KEY 256 T-KEYLEN
                T-JERR2
              IF T-KEYLEN = 7 AND T-KEY(1:7) = "command"
                 MOVE T-CHILD TO T-CMD-NODE
              ELSE
                 MOVE SPACES TO T-DETAIL
                 MOVE 1 TO T-DETAIL-PTR
                 STRING
                   "unknown field `" DELIMITED BY SIZE
                   T-KEY(1:T-KEYLEN) DELIMITED BY SIZE
                   "`, expected `command`" DELIMITED BY SIZE
                   INTO T-DETAIL WITH POINTER T-DETAIL-PTR
                 END-STRING
                 COMPUTE T-DETAILLEN = T-DETAIL-PTR - 1
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF T-DETAILLEN > 0
              PERFORM T-BUILD-ARGS-ERROR
              MOVE 0 TO T-REFUSE-RAN
              PERFORM T-REFUSE
              GOBACK
           END-IF
           IF T-CMD-NODE = 0
              MOVE "missing field `command`" TO T-DETAIL
              PERFORM T-TRIM-DETAIL
              PERFORM T-BUILD-ARGS-ERROR
              MOVE 0 TO T-REFUSE-RAN
              PERFORM T-REFUSE
              GOBACK
           END-IF
           CALL "JSON-TYPE" USING T-CMD-NODE T-TYPE
           IF T-TYPE NOT = 3
              MOVE "invalid type: expected a string" TO T-DETAIL
              PERFORM T-TRIM-DETAIL
              PERFORM T-BUILD-ARGS-ERROR
              MOVE 0 TO T-REFUSE-RAN
              PERFORM T-REFUSE
              GOBACK
           END-IF
           CALL "JSON-GET-STRING" USING T-CMD-NODE T-CMD 1048576
             T-CMDLEN T-JERR2
           IF T-JERR2 NOT = SPACES
              MOVE "string too long" TO T-DETAIL
              PERFORM T-TRIM-DETAIL
              PERFORM T-BUILD-ARGS-ERROR
              MOVE 0 TO T-REFUSE-RAN
              PERFORM T-REFUSE
              GOBACK
           END-IF
           CALL "sp_lead_lost" USING T-LEAD-LOST
           IF T-LEAD-LOST = 1
              MOVE "its lead is no longer running" TO T-ERRMSG
              PERFORM T-TRIM-ERRMSG
              MOVE 0 TO T-REFUSE-RAN
              PERFORM T-REFUSE
              GOBACK
           END-IF
           CALL "sp_cancel_requested" USING T-CANCEL
           IF T-CANCEL = 1
              MOVE "stopped_by_owner: you stopped it before execution"
                TO T-ERRMSG
              PERFORM T-TRIM-ERRMSG
              MOVE 0 TO T-REFUSE-RAN
              PERFORM T-REFUSE
              GOBACK
           END-IF
           CALL "sp_now_ms" USING T-START-MS
           CALL "SANDBOX-RUN" USING T-CMD T-CMDLEN L-LIMIT-MS
             T-SB-ENDKIND T-SB-ENDVAL T-SB-OUT T-SB-OUTMAX
             T-SB-OUTLEN T-SB-OMITTED T-SB-ERR T-SB-LEFT T-SB-KEPT
             T-SB-KEPTLEN T-SB-USED-PRESENT T-SB-USER-US
             T-SB-SYSTEM-US T-SB-PEAK-RSS T-SB-RSS-PRESENT
           CALL "sp_now_ms" USING T-END-MS
           COMPUTE L-DURATION-MS = T-END-MS - T-START-MS
           PERFORM T-TRIM-SB-ERR
           IF T-SB-ERRLEN > 0
              MOVE SPACES TO T-ERRMSG
              MOVE 1 TO T-ERRPTR
              IF T-SB-ERRLEN >= 20 AND
                 T-SB-ERR(1:20) = "sandbox_unavailable:"
                 MOVE 0 TO T-REFUSE-RAN
                 STRING
                   T-SB-ERR(1:T-SB-ERRLEN) DELIMITED BY SIZE
                   INTO T-ERRMSG WITH POINTER T-ERRPTR
                 END-STRING
              ELSE
                 MOVE 1 TO T-REFUSE-RAN
                 STRING
                   "exec_failed: " DELIMITED BY SIZE
                   T-SB-ERR(1:T-SB-ERRLEN) DELIMITED BY SIZE
                   INTO T-ERRMSG WITH POINTER T-ERRPTR
                 END-STRING
              END-IF
              COMPUTE T-ERRMSGLEN = T-ERRPTR - 1
              PERFORM T-REFUSE
              GOBACK
           END-IF
           IF T-SB-ENDKIND = 3 AND T-SB-ENDVAL = 0
              MOVE 0 TO T-REFUSE-RAN
              CALL "sp_lead_lost" USING T-LEAD-LOST
              IF T-LEAD-LOST = 1
                 MOVE "its lead is no longer running" TO T-ERRMSG
              ELSE
                 MOVE SPACES TO T-ERRMSG
                 STRING "stopped_by_owner: you stopped it before "
                   "execution" DELIMITED BY SIZE INTO T-ERRMSG
                 END-STRING
              END-IF
              PERFORM T-TRIM-ERRMSG
              PERFORM T-REFUSE
              GOBACK
           END-IF
           MOVE 1 TO L-RAN
           MOVE 1 TO L-OUT-PRESENT
           MOVE T-SB-OMITTED TO L-OMITTED
           MOVE T-SB-ENDKIND TO L-ENDKIND
           MOVE T-SB-ENDVAL TO L-ENDVAL
           MOVE T-SB-USED-PRESENT TO L-USED-PRESENT
           MOVE T-SB-USER-US TO L-USER-US
           MOVE T-SB-SYSTEM-US TO L-SYSTEM-US
           MOVE T-SB-PEAK-RSS TO L-PEAK-RSS
           MOVE T-SB-RSS-PRESENT TO L-RSS-PRESENT
           IF T-SB-OUTLEN > 0
              MOVE T-SB-OUT(1:T-SB-OUTLEN)
                TO L-OUTPUT(1:T-SB-OUTLEN)
           END-IF
           MOVE T-SB-OUTLEN TO L-OUTPUTLEN
           PERFORM T-UTF8-LOSSY
           IF T-FAIL = 1
              MOVE SPACES TO T-ERRMSG
              MOVE "resource_limit: command output too large"
                TO T-ERRMSG
              PERFORM T-TRIM-ERRMSG
              MOVE 1 TO T-REFUSE-RAN
              PERFORM T-REFUSE
              GOBACK
           END-IF
           PERFORM T-BUILD-RUN-ERROR
           IF T-SB-KEPTLEN > 0
              MOVE SPACES TO T-TROUBLE
              MOVE 1 TO T-RUN-ERRPTR
              STRING
                "a command moved protected files away. They are in "
                DELIMITED BY SIZE
                T-SB-KEPT(1:T-SB-KEPTLEN) DELIMITED BY SIZE
                INTO T-TROUBLE WITH POINTER T-RUN-ERRPTR
              END-STRING
              COMPUTE T-TROUBLELEN = T-RUN-ERRPTR - 1
              MOVE T-TROUBLE(1:T-TROUBLELEN)
                TO L-FAILMSG(1:T-TROUBLELEN)
              MOVE T-TROUBLELEN TO L-FAILMSGLEN
           END-IF
           IF T-RUNERR-PRESENT = 1
              MOVE T-RUN-ERR TO T-FINAL-ERR
              MOVE T-RUN-ERRLEN TO T-FINAL-ERRLEN
           ELSE
              IF T-TROUBLELEN > 0
                 MOVE T-TROUBLE TO T-FINAL-ERR
                 MOVE T-TROUBLELEN TO T-FINAL-ERRLEN
              END-IF
           END-IF
           IF T-FINAL-ERRLEN > 0
              MOVE 1 TO L-ERR-PRESENT
              MOVE T-FINAL-ERR(1:T-FINAL-ERRLEN)
                TO L-ERRMSG(1:T-FINAL-ERRLEN)
              MOVE T-FINAL-ERRLEN TO L-ERRMSGLEN
           END-IF
           PERFORM T-BUILD-CONTENT
           IF T-FAIL = 1 OR T-APPLEN > L-CONTENTMAX
              MOVE SPACES TO T-ERRMSG
              MOVE "resource_limit: tool result too large" TO T-ERRMSG
              PERFORM T-TRIM-ERRMSG
              MOVE 1 TO T-REFUSE-RAN
              PERFORM T-REFUSE
              GOBACK
           END-IF
           IF T-APPLEN > 0
              MOVE T-APP(1:T-APPLEN) TO L-CONTENT(1:T-APPLEN)
           END-IF
           MOVE T-APPLEN TO L-CONTENTLEN
           GOBACK.

       T-BUILD-PARSE-DETAIL.
           MOVE SPACES TO T-DETAIL
           MOVE 0 TO T-DETAILLEN
           MOVE 1 TO T-DETAIL-PTR
           IF T-JERR(1:13) = "duplicate_key"
              STRING
                "duplicate JSON key" DELIMITED BY SIZE
                INTO T-DETAIL WITH POINTER T-DETAIL-PTR
              END-STRING
           ELSE
              MOVE T-JERRPOS TO T-NUMVAL
              PERFORM T-FORMAT-NUM
              STRING
                "invalid JSON: " DELIMITED BY SIZE
                FUNCTION TRIM(T-JERR) DELIMITED BY SIZE
                " at position " DELIMITED BY SIZE
                T-NUM-S(1:T-NUMLEN) DELIMITED BY SIZE
                INTO T-DETAIL WITH POINTER T-DETAIL-PTR
              END-STRING
           END-IF
           COMPUTE T-DETAILLEN = T-DETAIL-PTR - 1
           EXIT.

       T-TRIM-DETAIL.
           MOVE 0 TO T-DETAILLEN
           PERFORM VARYING T-J FROM 512 BY -1 UNTIL T-J < 1 OR
              T-DETAIL(T-J:1) NOT = SPACE
              CONTINUE
           END-PERFORM
           MOVE T-J TO T-DETAILLEN
           EXIT.

       T-BUILD-ARGS-ERROR.
           MOVE SPACES TO T-ERRMSG
           MOVE 1 TO T-ERRPTR
           STRING
             'invalid_tool_arguments: expected {"command":"..."}: '
             DELIMITED BY SIZE
             T-DETAIL(1:T-DETAILLEN) DELIMITED BY SIZE
             INTO T-ERRMSG WITH POINTER T-ERRPTR
           END-STRING
           COMPUTE T-ERRMSGLEN = T-ERRPTR - 1
           EXIT.

       T-TRIM-ERRMSG.
           MOVE 0 TO T-ERRMSGLEN
           PERFORM VARYING T-J FROM 8192 BY -1 UNTIL T-J < 1 OR
              T-ERRMSG(T-J:1) NOT = SPACE
              CONTINUE
           END-PERFORM
           MOVE T-J TO T-ERRMSGLEN
           EXIT.

       T-TRIM-SB-ERR.
           MOVE 0 TO T-SB-ERRLEN
           PERFORM VARYING T-J FROM 512 BY -1 UNTIL T-J < 1 OR
              T-SB-ERR(T-J:1) NOT = SPACE
              CONTINUE
           END-PERFORM
           MOVE T-J TO T-SB-ERRLEN
           EXIT.

       T-TRIM-LEFT.
           MOVE 0 TO T-LEFTLEN
           PERFORM VARYING T-J FROM 512 BY -1 UNTIL T-J < 1 OR
              T-SB-LEFT(T-J:1) NOT = SPACE
              CONTINUE
           END-PERFORM
           MOVE T-J TO T-LEFTLEN
           EXIT.

       T-REFUSE.
           MOVE T-REFUSE-RAN TO L-RAN
           MOVE 1 TO L-ERR-PRESENT
           MOVE T-ERRMSG(1:T-ERRMSGLEN)
             TO L-ERRMSG(1:T-ERRMSGLEN)
           MOVE T-ERRMSGLEN TO L-ERRMSGLEN
           MOVE 0 TO L-USED-PRESENT L-USER-US L-SYSTEM-US
           MOVE 0 TO L-PEAK-RSS L-RSS-PRESENT L-OUT-PRESENT
           MOVE 0 TO L-OUTPUTLEN L-OMITTED L-ENDKIND L-ENDVAL
           MOVE 0 TO L-FAILMSGLEN
           MOVE SPACES TO L-FAILMSG
           MOVE SPACES TO T-ERRESC
           CALL "JSON-ESCAPE" USING T-ERRMSG T-ERRMSGLEN T-ERRESC
             T-ERRESCMAX T-ERRESCLEN T-JERR2
           IF T-JERR2 NOT = SPACES
              MOVE 0 TO T-ERRESCLEN
           END-IF
           PERFORM T-APP-RESET
           STRING
             '{"error":"' DELIMITED BY SIZE
             INTO T-APP WITH POINTER T-APP-PTR
           END-STRING
           PERFORM T-APP-APPEND-ERRESC
           STRING
             '"}' DELIMITED BY SIZE
             INTO T-APP WITH POINTER T-APP-PTR
           END-STRING
           COMPUTE T-APPLEN = T-APP-PTR - 1
           IF T-APPLEN <= L-CONTENTMAX
              MOVE T-APP(1:T-APPLEN) TO L-CONTENT(1:T-APPLEN)
              MOVE T-APPLEN TO L-CONTENTLEN
           ELSE
              MOVE 0 TO L-CONTENTLEN
           END-IF
           EXIT.

       T-BUILD-RUN-ERROR.
           MOVE 0 TO T-RUNERR-PRESENT
           MOVE SPACES TO T-RUN-ERR
           MOVE 0 TO T-RUN-ERRLEN
           EVALUATE T-SB-ENDKIND
              WHEN 0
                 CONTINUE
              WHEN 1
                 MOVE 1 TO T-RUNERR-PRESENT
                 MOVE T-SB-ENDVAL TO T-NUMVAL
                 PERFORM T-FORMAT-NUM
                 MOVE 1 TO T-RUN-ERRPTR
                 STRING
                   "killed_by_signal: ended by signal "
                   DELIMITED BY SIZE
                   T-NUM-S(1:T-NUMLEN) DELIMITED BY SIZE
                   INTO T-RUN-ERR WITH POINTER T-RUN-ERRPTR
                 END-STRING
                 COMPUTE T-RUN-ERRLEN = T-RUN-ERRPTR - 1
              WHEN 2
                 MOVE 1 TO T-RUNERR-PRESENT
                 MOVE "timed_out: command exceeded its time limit"
                   TO T-RUN-ERR
                 PERFORM T-TRIM-RUN-ERR
              WHEN 3
                 MOVE 1 TO T-RUNERR-PRESENT
                 MOVE "stopped_by_owner: you stopped it" TO T-RUN-ERR
                 PERFORM T-TRIM-RUN-ERR
              WHEN OTHER
                 MOVE 1 TO T-RUNERR-PRESENT
                 MOVE "exec_failed: unknown command ending" TO T-RUN-ERR
                 PERFORM T-TRIM-RUN-ERR
           END-EVALUATE
           PERFORM T-TRIM-LEFT
           IF T-LEFTLEN > 0
              IF T-RUNERR-PRESENT = 1
                 MOVE T-RUN-ERRLEN TO T-RUN-ERRPTR
                 ADD 1 TO T-RUN-ERRPTR
                 STRING
                   "; still_running: " DELIMITED BY SIZE
                   T-SB-LEFT(1:T-LEFTLEN) DELIMITED BY SIZE
                   INTO T-RUN-ERR WITH POINTER T-RUN-ERRPTR
                 END-STRING
                 COMPUTE T-RUN-ERRLEN = T-RUN-ERRPTR - 1
              ELSE
                 MOVE 1 TO T-RUNERR-PRESENT
                 MOVE 1 TO T-RUN-ERRPTR
                 STRING
                   "still_running: " DELIMITED BY SIZE
                   T-SB-LEFT(1:T-LEFTLEN) DELIMITED BY SIZE
                   INTO T-RUN-ERR WITH POINTER T-RUN-ERRPTR
                 END-STRING
                 COMPUTE T-RUN-ERRLEN = T-RUN-ERRPTR - 1
              END-IF
           END-IF
           EXIT.

       T-TRIM-RUN-ERR.
           MOVE 0 TO T-RUN-ERRLEN
           PERFORM VARYING T-J FROM 8192 BY -1 UNTIL T-J < 1 OR
              T-RUN-ERR(T-J:1) NOT = SPACE
              CONTINUE
           END-PERFORM
           MOVE T-J TO T-RUN-ERRLEN
           EXIT.

       T-BUILD-CONTENT.
           PERFORM T-APP-RESET
           STRING
             '{' DELIMITED BY SIZE
             INTO T-APP WITH POINTER T-APP-PTR
           END-STRING
           IF T-RUNERR-PRESENT = 1
              STRING
                '"error":"' DELIMITED BY SIZE
                INTO T-APP WITH POINTER T-APP-PTR
              END-STRING
              MOVE SPACES TO T-ERRESC
              CALL "JSON-ESCAPE" USING T-RUN-ERR T-RUN-ERRLEN
                T-ERRESC T-ERRESCMAX T-ERRESCLEN T-JERR2
              IF T-JERR2 NOT = SPACES
                 MOVE 1 TO T-FAIL
              END-IF
              PERFORM T-APP-APPEND-ERRESC
              STRING
                '",' DELIMITED BY SIZE
                INTO T-APP WITH POINTER T-APP-PTR
              END-STRING
           END-IF
           IF T-SB-ENDKIND = 0
              STRING
                '"exit_code":' DELIMITED BY SIZE
                INTO T-APP WITH POINTER T-APP-PTR
              END-STRING
              MOVE T-SB-ENDVAL TO T-NUMVAL
              PERFORM T-APP-APPEND-NUM
              STRING
                ',' DELIMITED BY SIZE
                INTO T-APP WITH POINTER T-APP-PTR
              END-STRING
           END-IF
           IF T-SB-OMITTED > 0
              STRING
                '"omitted_bytes":' DELIMITED BY SIZE
                INTO T-APP WITH POINTER T-APP-PTR
              END-STRING
              MOVE T-SB-OMITTED TO T-NUMVAL
              PERFORM T-APP-APPEND-NUM
              STRING
                ',' DELIMITED BY SIZE
                INTO T-APP WITH POINTER T-APP-PTR
              END-STRING
           END-IF
           STRING
             '"output":"' DELIMITED BY SIZE
             INTO T-APP WITH POINTER T-APP-PTR
           END-STRING
           MOVE SPACES TO T-ESC
           CALL "JSON-ESCAPE" USING T-UTF8 T-UTF8LEN T-ESC T-ESCMAX
             T-ESCLEN T-JERR2
           IF T-JERR2 NOT = SPACES
              MOVE 1 TO T-FAIL
           END-IF
           PERFORM T-APP-APPEND-ESC
           STRING
             '"}' DELIMITED BY SIZE
             INTO T-APP WITH POINTER T-APP-PTR
           END-STRING
           COMPUTE T-APPLEN = T-APP-PTR - 1
           IF T-APPLEN > T-APP-MAX
              MOVE 1 TO T-FAIL
           END-IF
           EXIT.

       T-APP-RESET.
           MOVE 1 TO T-APP-PTR
           MOVE 0 TO T-FAIL
           EXIT.

       T-APP-APPEND-SMALL.
           IF T-SMALLLEN > 0
              COMPUTE T-NEWPTR = T-APP-PTR + T-SMALLLEN - 1
              IF T-NEWPTR > T-APP-MAX
                 MOVE 1 TO T-FAIL
              ELSE
                 MOVE T-SMALL(1:T-SMALLLEN)
                   TO T-APP(T-APP-PTR:T-SMALLLEN)
                 ADD T-SMALLLEN TO T-APP-PTR
              END-IF
           END-IF
           EXIT.

       T-APP-APPEND-ESC.
           IF T-ESCLEN > 0
              COMPUTE T-NEWPTR = T-APP-PTR + T-ESCLEN - 1
              IF T-NEWPTR > T-APP-MAX
                 MOVE 1 TO T-FAIL
              ELSE
                 MOVE T-ESC(1:T-ESCLEN)
                   TO T-APP(T-APP-PTR:T-ESCLEN)
                 ADD T-ESCLEN TO T-APP-PTR
              END-IF
           END-IF
           EXIT.

       T-APP-APPEND-ERRESC.
           IF T-ERRESCLEN > 0
              COMPUTE T-NEWPTR = T-APP-PTR + T-ERRESCLEN - 1
              IF T-NEWPTR > T-APP-MAX
                 MOVE 1 TO T-FAIL
              ELSE
                 MOVE T-ERRESC(1:T-ERRESCLEN)
                   TO T-APP(T-APP-PTR:T-ERRESCLEN)
                 ADD T-ERRESCLEN TO T-APP-PTR
              END-IF
           END-IF
           EXIT.

       T-APP-APPEND-NUM.
           PERFORM T-FORMAT-NUM
           MOVE T-NUM-S(1:T-NUMLEN) TO T-SMALL(1:T-NUMLEN)
           MOVE T-NUMLEN TO T-SMALLLEN
           PERFORM T-APP-APPEND-SMALL
           EXIT.

       T-APP-APPEND-READ-PATH.
           MOVE T-R-LEN(T-I) TO T-SMALLLEN
           IF T-SMALLLEN > 0
              MOVE T-R-PATH-TEXT(T-I)(1:T-SMALLLEN)
                TO T-SMALL(1:T-SMALLLEN)
           END-IF
           PERFORM T-APP-APPEND-SMALL
           EXIT.

       T-APP-APPEND-WRITE-PATH.
           MOVE T-W-LEN(T-I) TO T-SMALLLEN
           IF T-SMALLLEN > 0
              MOVE T-W-PATH-TEXT(T-I)(1:T-SMALLLEN)
                TO T-SMALL(1:T-SMALLLEN)
           END-IF
           PERFORM T-APP-APPEND-SMALL
           EXIT.

       T-FORMAT-NUM.
           MOVE 0 TO T-NEG
           IF T-NUMVAL < 0
              MOVE 1 TO T-NEG
              COMPUTE T-NUMVAL = 0 - T-NUMVAL
           END-IF
           MOVE T-NUMVAL TO T-NUM-D
           MOVE T-NUM-D TO T-NUM-X
           MOVE SPACES TO T-NUM-S
           MOVE 0 TO T-NUMLEN T-STARTED
           IF T-NEG = 1
              MOVE "-" TO T-NUM-S(1:1)
              MOVE 1 TO T-NUMLEN
           END-IF
           PERFORM VARYING T-J FROM 1 BY 1 UNTIL T-J > 18
              IF T-STARTED = 0
                 IF T-NUM-X(T-J:1) NOT = SPACE
                    MOVE 1 TO T-STARTED
                    ADD 1 TO T-NUMLEN
                    MOVE T-NUM-X(T-J:1) TO T-NUM-S(T-NUMLEN:1)
                 END-IF
              ELSE
                 ADD 1 TO T-NUMLEN
                 MOVE T-NUM-X(T-J:1) TO T-NUM-S(T-NUMLEN:1)
              END-IF
           END-PERFORM
           IF T-STARTED = 0
              ADD 1 TO T-NUMLEN
              MOVE "0" TO T-NUM-S(T-NUMLEN:1)
           END-IF
           EXIT.

       T-BUILD-DESC.
           PERFORM T-APP-RESET
           STRING
             'Run a shell command (sh, with [[ ]] and <( )) in '
             DELIMITED BY SIZE INTO T-APP WITH POINTER T-APP-PTR
           END-STRING
           MOVE 1 TO T-I
           PERFORM T-APP-APPEND-READ-PATH
           STRING
             '. Readable directories: ' DELIMITED BY SIZE
             INTO T-APP WITH POINTER T-APP-PTR
           END-STRING
           PERFORM VARYING T-I FROM 1 BY 1 UNTIL T-I > T-R-COUNT
              PERFORM T-APP-APPEND-READ-PATH
              IF T-I < T-R-COUNT
                 STRING
                   ', ' DELIMITED BY SIZE
                   INTO T-APP WITH POINTER T-APP-PTR
                 END-STRING
              END-IF
           END-PERFORM
           STRING
             '. ' DELIMITED BY SIZE
             INTO T-APP WITH POINTER T-APP-PTR
           END-STRING
           IF T-W-COUNT = 0
              STRING
                'All files are read-only and network access is '
                DELIMITED BY SIZE
                'disabled. If the user asks for file changes, '
                DELIMITED BY SIZE
                'describe the proposed changes and note that they '
                DELIMITED BY SIZE
                'can continue in a writable role (/role lists '
                DELIMITED BY SIZE
                'available roles)' DELIMITED BY SIZE
                INTO T-APP WITH POINTER T-APP-PTR
              END-STRING
           ELSE
              STRING
                'Writable directories: ' DELIMITED BY SIZE
                INTO T-APP WITH POINTER T-APP-PTR
              END-STRING
              PERFORM VARYING T-I FROM 1 BY 1 UNTIL T-I > T-W-COUNT
                 PERFORM T-APP-APPEND-WRITE-PATH
                 IF T-I < T-W-COUNT
                    STRING
                      ', ' DELIMITED BY SIZE
                      INTO T-APP WITH POINTER T-APP-PTR
                    END-STRING
                 END-IF
              END-PERFORM
              STRING
                '. You can edit files with standard tools such '
                DELIMITED BY SIZE
                'as git apply, perl -pi, or shell redirection. '
                DELIMITED BY SIZE
                'All changes are recorded and shown to the user, '
                DELIMITED BY SIZE
                'who can undo them. All other paths, .git '
                DELIMITED BY SIZE
                'directories, and editor or agent configuration '
                DELIMITED BY SIZE
                'files remain protected. Network access is '
                DELIMITED BY SIZE
                'disabled' DELIMITED BY SIZE
                INTO T-APP WITH POINTER T-APP-PTR
              END-STRING
           END-IF
           STRING
             '. $TMPDIR is writable and deleted after the '
             DELIMITED BY SIZE
             'command finishes. If output exceeds '
             DELIMITED BY SIZE
             INTO T-APP WITH POINTER T-APP-PTR
           END-STRING
           MOVE T-MAXOUT TO T-NUMVAL
           PERFORM T-APP-APPEND-NUM
           STRING
             ' bytes, the middle is omitted and omitted_bytes '
             DELIMITED BY SIZE
             'reports how many bytes were dropped; read the file '
             DELIMITED BY SIZE
             'or output in smaller slices before making claims '
             DELIMITED BY SIZE
             'about omitted content. This turn allows '
             DELIMITED BY SIZE
             INTO T-APP WITH POINTER T-APP-PTR
           END-STRING
           MOVE L-REQUESTS TO T-NUMVAL
           IF L-REQUESTS < 0
              COMPUTE T-NUMVAL = L-REQUESTS + 4294967296
           END-IF
           PERFORM T-APP-APPEND-NUM
           STRING
             ' model requests, with the last request reserved '
             DELIMITED BY SIZE
             'for your final answer; batch independent commands '
             DELIMITED BY SIZE
             'into a single response. Skein will notify you when '
             DELIMITED BY SIZE
             'to stop calling tools and answer.'
             DELIMITED BY SIZE
             INTO T-APP WITH POINTER T-APP-PTR
           END-STRING
           COMPUTE T-DESCLEN = T-APP-PTR - 1
           IF T-FAIL = 1 OR T-DESCLEN > T-APP-MAX
              MOVE 1 TO T-FAIL
           END-IF
           EXIT.

       T-UTF8-LOSSY.
           MOVE 0 TO T-UTF8LEN
           MOVE 1 TO T-U-I
           MOVE 0 TO T-FAIL
           PERFORM UNTIL T-U-I > T-SB-OUTLEN
              MOVE T-SB-OUT(T-U-I:1) TO T-U-CH
              MOVE FUNCTION ORD(T-U-CH) TO T-U-ORD
              SUBTRACT 1 FROM T-U-ORD
              EVALUATE TRUE
                 WHEN T-U-ORD < 128
                    MOVE 1 TO T-PUTLEN
                    PERFORM T-UTF8-PUT
                    ADD 1 TO T-U-I
                 WHEN T-U-ORD >= 194 AND T-U-ORD <= 223
                    PERFORM T-UTF8-2
                 WHEN T-U-ORD >= 224 AND T-U-ORD <= 239
                    PERFORM T-UTF8-3
                 WHEN T-U-ORD >= 240 AND T-U-ORD <= 244
                    PERFORM T-UTF8-4
                 WHEN OTHER
                    PERFORM T-UTF8-REPL
                    ADD 1 TO T-U-I
              END-EVALUATE
              IF T-FAIL = 1
                 EXIT PERFORM
              END-IF
           END-PERFORM
           EXIT.

       T-UTF8-2.
           IF T-U-I + 1 > T-SB-OUTLEN
              PERFORM T-UTF8-REPL
              MOVE T-SB-OUTLEN TO T-U-I
              ADD 1 TO T-U-I
              EXIT PARAGRAPH
           END-IF
           MOVE T-SB-OUT(T-U-I + 1:1) TO T-U-CH2
           MOVE FUNCTION ORD(T-U-CH2) TO T-U-ORD2
           SUBTRACT 1 FROM T-U-ORD2
           IF T-U-ORD2 < 128 OR T-U-ORD2 > 191
              PERFORM T-UTF8-REPL
              ADD 1 TO T-U-I
           ELSE
              MOVE 2 TO T-PUTLEN
              PERFORM T-UTF8-PUT
              ADD 2 TO T-U-I
           END-IF
           EXIT.

       T-UTF8-3.
           IF T-U-I + 1 > T-SB-OUTLEN
              PERFORM T-UTF8-REPL
              MOVE T-SB-OUTLEN TO T-U-I
              ADD 1 TO T-U-I
              EXIT PARAGRAPH
           END-IF
           MOVE T-SB-OUT(T-U-I + 1:1) TO T-U-CH2
           MOVE FUNCTION ORD(T-U-CH2) TO T-U-ORD2
           SUBTRACT 1 FROM T-U-ORD2
           MOVE 128 TO T-U-LO
           MOVE 191 TO T-U-HI
           IF T-U-ORD = 224
              MOVE 160 TO T-U-LO
           END-IF
           IF T-U-ORD = 237
              MOVE 159 TO T-U-HI
           END-IF
           IF T-U-ORD2 < T-U-LO OR T-U-ORD2 > T-U-HI
              PERFORM T-UTF8-REPL
              ADD 1 TO T-U-I
              EXIT PARAGRAPH
           END-IF
           IF T-U-I + 2 > T-SB-OUTLEN
              PERFORM T-UTF8-REPL
              MOVE T-SB-OUTLEN TO T-U-I
              ADD 1 TO T-U-I
              EXIT PARAGRAPH
           END-IF
           MOVE T-SB-OUT(T-U-I + 2:1) TO T-U-CH3
           MOVE FUNCTION ORD(T-U-CH3) TO T-U-ORD3
           SUBTRACT 1 FROM T-U-ORD3
           IF T-U-ORD3 < 128 OR T-U-ORD3 > 191
              PERFORM T-UTF8-REPL
              ADD 2 TO T-U-I
              EXIT PARAGRAPH
           END-IF
           MOVE 3 TO T-PUTLEN
           PERFORM T-UTF8-PUT
           ADD 3 TO T-U-I
           EXIT.

       T-UTF8-4.
           IF T-U-I + 1 > T-SB-OUTLEN
              PERFORM T-UTF8-REPL
              MOVE T-SB-OUTLEN TO T-U-I
              ADD 1 TO T-U-I
              EXIT PARAGRAPH
           END-IF
           MOVE T-SB-OUT(T-U-I + 1:1) TO T-U-CH2
           MOVE FUNCTION ORD(T-U-CH2) TO T-U-ORD2
           SUBTRACT 1 FROM T-U-ORD2
           MOVE 128 TO T-U-LO
           MOVE 191 TO T-U-HI
           IF T-U-ORD = 240
              MOVE 144 TO T-U-LO
           END-IF
           IF T-U-ORD = 244
              MOVE 143 TO T-U-HI
           END-IF
           IF T-U-ORD2 < T-U-LO OR T-U-ORD2 > T-U-HI
              PERFORM T-UTF8-REPL
              ADD 1 TO T-U-I
              EXIT PARAGRAPH
           END-IF
           IF T-U-I + 2 > T-SB-OUTLEN
              PERFORM T-UTF8-REPL
              MOVE T-SB-OUTLEN TO T-U-I
              ADD 1 TO T-U-I
              EXIT PARAGRAPH
           END-IF
           MOVE T-SB-OUT(T-U-I + 2:1) TO T-U-CH3
           MOVE FUNCTION ORD(T-U-CH3) TO T-U-ORD3
           SUBTRACT 1 FROM T-U-ORD3
           IF T-U-ORD3 < 128 OR T-U-ORD3 > 191
              PERFORM T-UTF8-REPL
              ADD 2 TO T-U-I
              EXIT PARAGRAPH
           END-IF
           IF T-U-I + 3 > T-SB-OUTLEN
              PERFORM T-UTF8-REPL
              MOVE T-SB-OUTLEN TO T-U-I
              ADD 1 TO T-U-I
              EXIT PARAGRAPH
           END-IF
           MOVE T-SB-OUT(T-U-I + 3:1) TO T-U-CH4
           MOVE FUNCTION ORD(T-U-CH4) TO T-U-ORD4
           SUBTRACT 1 FROM T-U-ORD4
           IF T-U-ORD4 < 128 OR T-U-ORD4 > 191
              PERFORM T-UTF8-REPL
              ADD 3 TO T-U-I
              EXIT PARAGRAPH
           END-IF
           MOVE 4 TO T-PUTLEN
           PERFORM T-UTF8-PUT
           ADD 4 TO T-U-I
           EXIT.

       T-UTF8-REPL.
           IF T-UTF8LEN + 3 > T-UTF8MAX
              MOVE 1 TO T-FAIL
           ELSE
              MOVE FUNCTION CHAR(240) TO T-UTF8(T-UTF8LEN + 1:1)
              MOVE FUNCTION CHAR(192) TO T-UTF8(T-UTF8LEN + 2:1)
              MOVE FUNCTION CHAR(190) TO T-UTF8(T-UTF8LEN + 3:1)
              ADD 3 TO T-UTF8LEN
           END-IF
           EXIT.

       T-UTF8-PUT.
           IF T-UTF8LEN + T-PUTLEN > T-UTF8MAX
              MOVE 1 TO T-FAIL
           ELSE
              MOVE T-SB-OUT(T-U-I:T-PUTLEN)
                TO T-UTF8(T-UTF8LEN + 1:T-PUTLEN)
              ADD T-PUTLEN TO T-UTF8LEN
           END-IF
           EXIT.

       END PROGRAM TOOL.
