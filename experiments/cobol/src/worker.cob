       IDENTIFICATION DIVISION.
       PROGRAM-ID. WORKER.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 WK-INMAX PIC S9(9) COMP-5 VALUE 4194304.
       01 WK-IN PIC X(4194304).
       01 WK-INLEN PIC S9(9) COMP-5.
       01 WK-RC PIC S9(9) COMP-5.
       01 WK-ROOT PIC S9(9) COMP-5.
       01 WK-NODE PIC S9(9) COMP-5.
       01 WK-CHILD PIC S9(9) COMP-5.
       01 WK-PROV-ROOT PIC S9(9) COMP-5.
       01 WK-BILL-NODE PIC S9(9) COMP-5.
       01 WK-TYPE PIC S9(9) COMP-5.
       01 WK-OK PIC S9(9) COMP-5.
       01 WK-JERR PIC X(32).
       01 WK-JERRPOS PIC S9(9) COMP-5.
       01 WK-KEY PIC X(256).
       01 WK-KEYLEN PIC S9(9) COMP-5.
       01 WK-VAL PIC S9(18) COMP-5.
       01 WK-FAIL PIC S9(4) COMP-5 VALUE 0.
       01 WK-FIELD-PRESENT PIC S9(4) COMP-5.
       01 WK-BAD PIC S9(4) COMP-5.
       01 WK-I PIC S9(9) COMP-5.
       01 WK-STR PIC X(1048576).
       01 WK-STRMAX PIC S9(9) COMP-5 VALUE 1048576.
       01 WK-STRLEN PIC S9(9) COMP-5.
       01 WK-ESC PIC X(6291456).
       01 WK-ESCMAX PIC S9(9) COMP-5 VALUE 6291456.
       01 WK-ESCLEN PIC S9(9) COMP-5.
       01 WK-CHUNK PIC X(1024).
       01 WK-CHUNKLEN PIC S9(9) COMP-5.
       01 WK-PAYLOAD PIC X(4194304).
       01 WK-PAYLOADLEN PIC S9(9) COMP-5.
       01 WK-PROFILE PIC X(4194304).
       01 WK-PROFILELEN PIC S9(9) COMP-5.
       01 WK-PROFILE-SHA PIC X(64).
       01 WK-SHA PIC X(64).
       01 WK-EMPTY PIC X VALUE SPACE.
       01 WK-ZERO PIC S9(9) COMP-5 VALUE 0.
       01 WK-ERRBUF PIC X(512).
       01 WK-ERRMSG PIC X(512).
       01 WK-ERRMSGLEN PIC S9(9) COMP-5.
       01 WK-NUM-VAL PIC 9(18) COMP-5.
       01 WK-FMT-D PIC Z(17)9.
       01 WK-FMT-X PIC X(18).
       01 WK-FMT-X2 PIC X(18).
       01 WK-NUMLEN PIC S9(9) COMP-5.
       01 WK-LEAD PIC X(4096).
       01 WK-LEADLEN PIC S9(9) COMP-5.
       01 WK-NAME PIC X(256).
       01 WK-NAMELEN PIC S9(9) COMP-5.
       01 WK-ROLE PIC X(256).
       01 WK-ROLELEN PIC S9(9) COMP-5.
       01 WK-TASK PIC X(1048576).
       01 WK-TASKLEN PIC S9(9) COMP-5.
       01 WK-GIVEN PIC X(1048576).
       01 WK-GIVENLEN PIC S9(9) COMP-5.
       01 WK-GIVEN-PRESENT PIC S9(4) COMP-5.
       01 WK-FOLDER PIC X(4096).
       01 WK-FOLDERLEN PIC S9(9) COMP-5.
       01 WK-SYSTEM PIC X(1048576).
       01 WK-SYSTEMLEN PIC S9(9) COMP-5.
       01 WK-SYSTEM-PRESENT PIC S9(4) COMP-5.
       01 WK-R-NAME PIC X(1024).
       01 WK-R-NAMELEN PIC S9(9) COMP-5.
       01 WK-R-URL PIC X(1024).
       01 WK-R-URLLEN PIC S9(9) COMP-5.
       01 WK-R-MODEL PIC X(512).
       01 WK-R-MODELLEN PIC S9(9) COMP-5.
       01 WK-R-BILLING PIC X(32).
       01 WK-R-BILLINGLEN PIC S9(9) COMP-5.
       01 WK-R-EFFORT PIC X(256).
       01 WK-R-EFFORTLEN PIC S9(9) COMP-5.
       01 WK-R-EFFORT-PRESENT PIC S9(4) COMP-5.
       01 WK-R-STREAM PIC S9(4) COMP-5.
       01 WK-R-STREAM-PRESENT PIC S9(4) COMP-5.
       01 WK-TIMEOUT PIC S9(18) COMP-5.
       01 WK-HELPERS-DIR PIC X(4096).
       01 WK-HELPERS-DIRLEN PIC S9(9) COMP-5.
       01 WK-THREAD-DIR PIC X(4096).
       01 WK-THREAD-DIRLEN PIC S9(9) COMP-5.
       01 WK-JOURNAL-PATH PIC X(4096).
       01 WK-JOURNAL-PATHLEN PIC S9(9) COMP-5.
       01 WK-DIRMODE PIC S9(9) COMP-5 VALUE 448.
       01 WK-EXISTS PIC S9(9) COMP-5.
       01 WK-THREAD-ID PIC X(32).
       01 WK-WALL-MS PIC S9(18) COMP-5.
       01 WK-NOW-BEGIN PIC S9(18) COMP-5.
       01 WK-NOW-END PIC S9(18) COMP-5.
       01 WK-DURATION PIC S9(18) COMP-5.
       01 WK-MID PIC X(32).
       01 WK-MIDLEN PIC S9(9) COMP-5.
       01 WK-OUT PIC X(1048576).
       01 WK-OUTMAX PIC S9(9) COMP-5 VALUE 1048576.
       01 WK-OUTLEN PIC S9(9) COMP-5.
       01 WK-PROV-ERR PIC X(512).
       01 WK-REQBODY PIC X(4194304).
       01 WK-REQBODYMAX PIC S9(9) COMP-5 VALUE 4194304.
       01 WK-REQBODYLEN PIC S9(9) COMP-5.
       01 WK-STATUS-NAME PIC X(32).
       01 WK-STATUS-NAMELEN PIC S9(9) COMP-5.
       01 WK-HTTP-PRESENT PIC S9(4) COMP-5.
       01 WK-HTTP-VAL PIC S9(18) COMP-5.
       01 WK-RESP-MODEL PIC X(1024).
       01 WK-RESP-MODELMAX PIC S9(9) COMP-5 VALUE 1024.
       01 WK-RESP-MODELLEN PIC S9(9) COMP-5.
       01 WK-RESP-MODEL-PRESENT PIC S9(4) COMP-5.
       01 WK-PROMPT-PRESENT PIC S9(4) COMP-5.
       01 WK-PROMPT-VAL PIC S9(18) COMP-5.
       01 WK-COMPLETION-PRESENT PIC S9(4) COMP-5.
       01 WK-COMPLETION-VAL PIC S9(18) COMP-5.
       01 WK-TEXT PIC X(1048576).
       01 WK-TEXTMAX PIC S9(9) COMP-5 VALUE 1048576.
       01 WK-TEXTLEN PIC S9(9) COMP-5.
       01 WK-TOOLCALLS PIC X(1048576).
       01 WK-TOOLCALLSMAX PIC S9(9) COMP-5 VALUE 1048576.
       01 WK-TOOLCALLS-LEN PIC S9(9) COMP-5.
       01 WK-ERROR PIC X(4096).
       01 WK-ERRORMAX PIC S9(9) COMP-5 VALUE 4096.
       01 WK-ERRORLEN PIC S9(9) COMP-5.
       01 WK-ERROR-PRESENT PIC S9(4) COMP-5.
       01 WK-AGAIN-PRESENT PIC S9(4) COMP-5.
       01 WK-AGAIN-VAL PIC S9(18) COMP-5.
       01 WK-BILL-STATUS PIC X(16).
       01 WK-BILL-STATUSLEN PIC S9(9) COMP-5.
       01 WK-BILL-REASON PIC X(1024).
       01 WK-BILL-REASONMAX PIC S9(9) COMP-5 VALUE 1024.
       01 WK-BILL-REASONLEN PIC S9(9) COMP-5.
       01 WK-BILL-COST-RAW PIC X(128).
       01 WK-BILL-COST-MAX PIC S9(9) COMP-5 VALUE 128.
       01 WK-BILL-COST-RAWLEN PIC S9(9) COMP-5.
       PROCEDURE DIVISION.
           MOVE 0 TO WK-FAIL
           MOVE SPACES TO WK-ERRMSG
           MOVE 0 TO WK-ERRMSGLEN
           MOVE 0 TO WK-GIVEN-PRESENT WK-SYSTEM-PRESENT
           MOVE 0 TO WK-R-EFFORT-PRESENT WK-R-STREAM-PRESENT
           MOVE 0 TO WK-R-STREAM
           MOVE 5000 TO WK-TIMEOUT
           PERFORM WK-READ-JOB
           IF WK-FAIL = 1
              PERFORM WK-FAIL-EXIT
           END-IF
           PERFORM WK-MKDIR
           IF WK-FAIL = 1
              PERFORM WK-FAIL-EXIT
           END-IF
           PERFORM WK-OPEN-TERMS
           IF WK-FAIL = 1
              PERFORM WK-FAIL-EXIT
           END-IF
           PERFORM WK-SAY
           IF WK-FAIL = 1
              PERFORM WK-FAIL-EXIT
           END-IF
           PERFORM WK-CALL-MODEL
           IF WK-FAIL = 1
              PERFORM WK-FAIL-EXIT
           END-IF
           DISPLAY '{"ok":true}'
           MOVE 0 TO RETURN-CODE
           STOP RUN.

       WK-FAIL-EXIT.
           PERFORM WK-EMIT-ERROR
           MOVE 1 TO RETURN-CODE
           STOP RUN.

       WK-EMIT-ERROR.
           MOVE 0 TO WK-ERRMSGLEN
           PERFORM VARYING WK-I FROM 512 BY -1
              UNTIL WK-I < 1
              IF WK-ERRMSG(WK-I:1) NOT = SPACE
                 MOVE WK-I TO WK-ERRMSGLEN
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF WK-ERRMSGLEN = 0
              MOVE "worker failed" TO WK-ERRMSG
              MOVE 13 TO WK-ERRMSGLEN
           END-IF
           MOVE 0 TO WK-ESCLEN
           MOVE SPACES TO WK-JERR
           CALL "JSON-ESCAPE" USING WK-ERRMSG WK-ERRMSGLEN
             WK-ESC WK-ESCMAX WK-ESCLEN WK-JERR
           IF FUNCTION TRIM(WK-JERR) NOT = SPACES
              MOVE "worker failed" TO WK-ERRMSG
              MOVE 13 TO WK-ERRMSGLEN
              MOVE 0 TO WK-ESCLEN
              CALL "JSON-ESCAPE" USING WK-ERRMSG WK-ERRMSGLEN
                WK-ESC WK-ESCMAX WK-ESCLEN WK-JERR
           END-IF
           IF WK-ESCLEN > 0
              DISPLAY '{"error":"' WK-ESC(1:WK-ESCLEN) '"}'
                UPON STDERR
           ELSE
              DISPLAY '{"error":""}' UPON STDERR
           END-IF
           EXIT.

       WK-LOOKUP-KEY.
           CALL "JSON-FIND" USING WK-NODE WK-KEY WK-KEYLEN WK-CHILD
           EXIT.

       WK-REQ-STR.
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM WK-LOOKUP-KEY
           IF WK-CHILD = 0
              MOVE 1 TO WK-FAIL
              MOVE SPACES TO WK-ERRMSG
              STRING "missing field `" WK-KEY(1:WK-KEYLEN) "`"
                DELIMITED BY SIZE INTO WK-ERRMSG
              END-STRING
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING WK-CHILD WK-TYPE
           IF WK-TYPE NOT = 3
              MOVE 1 TO WK-FAIL
              MOVE SPACES TO WK-ERRMSG
              STRING "field `" WK-KEY(1:WK-KEYLEN)
                "`: expected string"
                DELIMITED BY SIZE INTO WK-ERRMSG
              END-STRING
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO WK-JERR
           MOVE 0 TO WK-STRLEN
           CALL "JSON-GET-STRING" USING WK-CHILD WK-STR
             WK-STRMAX WK-STRLEN WK-JERR
           IF FUNCTION TRIM(WK-JERR) NOT = SPACES
              MOVE 1 TO WK-FAIL
              MOVE SPACES TO WK-ERRMSG
              STRING "field `" WK-KEY(1:WK-KEYLEN)
                "`: invalid string"
                DELIMITED BY SIZE INTO WK-ERRMSG
              END-STRING
           END-IF
           EXIT.

       WK-OPT-STR.
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO WK-FIELD-PRESENT
           PERFORM WK-LOOKUP-KEY
           IF WK-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING WK-CHILD WK-TYPE
           IF WK-TYPE = 7
              EXIT PARAGRAPH
           END-IF
           IF WK-TYPE NOT = 3
              MOVE 1 TO WK-FAIL
              MOVE SPACES TO WK-ERRMSG
              STRING "field `" WK-KEY(1:WK-KEYLEN)
                "`: expected string"
                DELIMITED BY SIZE INTO WK-ERRMSG
              END-STRING
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO WK-JERR
           MOVE 0 TO WK-STRLEN
           CALL "JSON-GET-STRING" USING WK-CHILD WK-STR
             WK-STRMAX WK-STRLEN WK-JERR
           IF FUNCTION TRIM(WK-JERR) NOT = SPACES
              MOVE 1 TO WK-FAIL
              MOVE SPACES TO WK-ERRMSG
              STRING "field `" WK-KEY(1:WK-KEYLEN)
                "`: invalid string"
                DELIMITED BY SIZE INTO WK-ERRMSG
              END-STRING
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO WK-FIELD-PRESENT
           EXIT.

       WK-READ-JOB.
           MOVE 0 TO WK-INLEN
           CALL "sp_read_stdin" USING WK-IN WK-INMAX WK-INLEN
             RETURNING WK-RC
           IF WK-RC NOT = 0
              MOVE 1 TO WK-FAIL
              MOVE "cannot read stdin" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO WK-JERR
           CALL "JSON-PARSE" USING WK-IN WK-INLEN WK-ROOT WK-JERR
             WK-JERRPOS
           IF WK-ROOT = 0
              MOVE 1 TO WK-FAIL
              MOVE "invalid job JSON" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING WK-ROOT WK-TYPE
           IF WK-TYPE NOT = 1
              MOVE 1 TO WK-FAIL
              MOVE "job must be an object" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           MOVE WK-ROOT TO WK-NODE
      * Lead directory.
           MOVE "lead" TO WK-KEY
           MOVE 4 TO WK-KEYLEN
           PERFORM WK-REQ-STR
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF WK-STRLEN < 1 OR WK-STRLEN > 4096
              MOVE 1 TO WK-FAIL
              MOVE "field `lead`: invalid length" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           MOVE WK-STR(1:WK-STRLEN) TO WK-LEAD(1:WK-STRLEN)
           MOVE WK-STRLEN TO WK-LEADLEN
      * Subagent name.
           MOVE "name" TO WK-KEY
           MOVE 4 TO WK-KEYLEN
           PERFORM WK-REQ-STR
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF WK-STRLEN < 1 OR WK-STRLEN > 256
              MOVE 1 TO WK-FAIL
              MOVE "invalid subagent name" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO WK-BAD
           PERFORM VARYING WK-I FROM 1 BY 1
              UNTIL WK-I > WK-STRLEN
              IF WK-STR(WK-I:1) = "/" OR WK-STR(WK-I:1) = X"00"
                 MOVE 1 TO WK-BAD
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF WK-BAD = 1
              MOVE 1 TO WK-FAIL
              MOVE "invalid subagent name" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           IF WK-STRLEN = 1 AND WK-STR(1:1) = "."
              MOVE 1 TO WK-FAIL
              MOVE "invalid subagent name" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           IF WK-STRLEN = 2 AND WK-STR(1:2) = ".."
              MOVE 1 TO WK-FAIL
              MOVE "invalid subagent name" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           MOVE WK-STR(1:WK-STRLEN) TO WK-NAME(1:WK-STRLEN)
           MOVE WK-STRLEN TO WK-NAMELEN
      * Role and task.
           MOVE "role" TO WK-KEY
           MOVE 4 TO WK-KEYLEN
           PERFORM WK-REQ-STR
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF WK-STRLEN > 256
              MOVE 1 TO WK-FAIL
              MOVE "field `role`: too long" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           IF WK-STRLEN > 0
              MOVE WK-STR(1:WK-STRLEN) TO WK-ROLE(1:WK-STRLEN)
           END-IF
           MOVE WK-STRLEN TO WK-ROLELEN
           MOVE "task" TO WK-KEY
           MOVE 4 TO WK-KEYLEN
           PERFORM WK-REQ-STR
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF WK-STRLEN > 0
              MOVE WK-STR(1:WK-STRLEN) TO WK-TASK(1:WK-STRLEN)
           END-IF
           MOVE WK-STRLEN TO WK-TASKLEN
      * Optional piped material.
           MOVE "given" TO WK-KEY
           MOVE 5 TO WK-KEYLEN
           PERFORM WK-OPT-STR
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF WK-FIELD-PRESENT = 1
              IF WK-STRLEN > 0
                 MOVE WK-STR(1:WK-STRLEN) TO WK-GIVEN(1:WK-STRLEN)
              END-IF
              MOVE WK-STRLEN TO WK-GIVENLEN
              MOVE 1 TO WK-GIVEN-PRESENT
           END-IF
      * Terms folder defaults to the lead directory.
           MOVE "folder" TO WK-KEY
           MOVE 6 TO WK-KEYLEN
           PERFORM WK-OPT-STR
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF WK-FIELD-PRESENT = 1
              IF WK-STRLEN > 4096
                 MOVE 1 TO WK-FAIL
                 MOVE "field `folder`: too long" TO WK-ERRMSG
                 EXIT PARAGRAPH
              END-IF
              IF WK-STRLEN > 0
                 MOVE WK-STR(1:WK-STRLEN) TO WK-FOLDER(1:WK-STRLEN)
              END-IF
              MOVE WK-STRLEN TO WK-FOLDERLEN
           ELSE
              IF WK-LEADLEN > 0
                 MOVE WK-LEAD(1:WK-LEADLEN)
                   TO WK-FOLDER(1:WK-LEADLEN)
              END-IF
              MOVE WK-LEADLEN TO WK-FOLDERLEN
           END-IF
      * Optional system prompt.
           MOVE "system" TO WK-KEY
           MOVE 6 TO WK-KEYLEN
           PERFORM WK-OPT-STR
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF WK-FIELD-PRESENT = 1
              IF WK-STRLEN > 0
                 MOVE WK-STR(1:WK-STRLEN) TO WK-SYSTEM(1:WK-STRLEN)
              END-IF
              MOVE WK-STRLEN TO WK-SYSTEMLEN
              MOVE 1 TO WK-SYSTEM-PRESENT
           END-IF
      * Route object.
           MOVE "route" TO WK-KEY
           MOVE 5 TO WK-KEYLEN
           PERFORM WK-LOOKUP-KEY
           IF WK-CHILD = 0
              MOVE 1 TO WK-FAIL
              MOVE "job requires route object" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING WK-CHILD WK-TYPE
           IF WK-TYPE NOT = 1
              MOVE 1 TO WK-FAIL
              MOVE "job requires route object" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           MOVE WK-CHILD TO WK-NODE
           MOVE "name" TO WK-KEY
           MOVE 4 TO WK-KEYLEN
           PERFORM WK-REQ-STR
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF WK-STRLEN < 1 OR WK-STRLEN > 1024
              MOVE 1 TO WK-FAIL
              MOVE "field `name`: invalid length" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           IF WK-STRLEN > 0
              MOVE WK-STR(1:WK-STRLEN) TO WK-R-NAME(1:WK-STRLEN)
           END-IF
           MOVE WK-STRLEN TO WK-R-NAMELEN
           MOVE "base_url" TO WK-KEY
           MOVE 8 TO WK-KEYLEN
           PERFORM WK-REQ-STR
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF WK-STRLEN < 1 OR WK-STRLEN > 1024
              MOVE 1 TO WK-FAIL
              MOVE "field `base_url`: invalid length" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           IF WK-STRLEN > 0
              MOVE WK-STR(1:WK-STRLEN) TO WK-R-URL(1:WK-STRLEN)
           END-IF
           MOVE WK-STRLEN TO WK-R-URLLEN
           MOVE "model" TO WK-KEY
           MOVE 5 TO WK-KEYLEN
           PERFORM WK-REQ-STR
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF WK-STRLEN < 1 OR WK-STRLEN > 512
              MOVE 1 TO WK-FAIL
              MOVE "field `model`: invalid length" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           IF WK-STRLEN > 0
              MOVE WK-STR(1:WK-STRLEN) TO WK-R-MODEL(1:WK-STRLEN)
           END-IF
           MOVE WK-STRLEN TO WK-R-MODELLEN
           MOVE "billing" TO WK-KEY
           MOVE 7 TO WK-KEYLEN
           PERFORM WK-REQ-STR
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF WK-STRLEN > 32
              MOVE 1 TO WK-FAIL
              MOVE "field `billing`: too long" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           IF WK-STRLEN > 0
              MOVE WK-STR(1:WK-STRLEN) TO WK-R-BILLING(1:WK-STRLEN)
           END-IF
           MOVE WK-STRLEN TO WK-R-BILLINGLEN
           EVALUATE TRUE
              WHEN WK-R-BILLINGLEN = 5 AND
                   WK-R-BILLING(1:5) = "local"
                 CONTINUE
              WHEN WK-R-BILLINGLEN = 12 AND
                   WK-R-BILLING(1:12) = "subscription"
                 CONTINUE
              WHEN WK-R-BILLINGLEN = 7 AND
                   WK-R-BILLING(1:7) = "metered"
                 CONTINUE
              WHEN OTHER
                 MOVE 1 TO WK-FAIL
                 MOVE "field `billing`: unknown value" TO WK-ERRMSG
                 EXIT PARAGRAPH
           END-EVALUATE
           MOVE "effort" TO WK-KEY
           MOVE 6 TO WK-KEYLEN
           PERFORM WK-OPT-STR
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF WK-FIELD-PRESENT = 1
              IF WK-STRLEN > 256
                 MOVE 1 TO WK-FAIL
                 MOVE "field `effort`: too long" TO WK-ERRMSG
                 EXIT PARAGRAPH
              END-IF
              IF WK-STRLEN > 0
                 MOVE WK-STR(1:WK-STRLEN)
                   TO WK-R-EFFORT(1:WK-STRLEN)
              END-IF
              MOVE WK-STRLEN TO WK-R-EFFORTLEN
              MOVE 1 TO WK-R-EFFORT-PRESENT
           END-IF
           MOVE "stream" TO WK-KEY
           MOVE 6 TO WK-KEYLEN
           PERFORM WK-LOOKUP-KEY
           IF WK-CHILD > 0
              CALL "JSON-TYPE" USING WK-CHILD WK-TYPE
              EVALUATE WK-TYPE
                 WHEN 7
                    CONTINUE
                 WHEN 5
                    MOVE 1 TO WK-R-STREAM
                    MOVE 1 TO WK-R-STREAM-PRESENT
                 WHEN 6
                    MOVE 0 TO WK-R-STREAM
                    MOVE 1 TO WK-R-STREAM-PRESENT
                 WHEN OTHER
                    MOVE 1 TO WK-FAIL
                    MOVE "field `stream`: expected bool"
                      TO WK-ERRMSG
                    EXIT PARAGRAPH
              END-EVALUATE
           END-IF
           MOVE WK-ROOT TO WK-NODE
           MOVE "timeout_ms" TO WK-KEY
           MOVE 10 TO WK-KEYLEN
           PERFORM WK-LOOKUP-KEY
           IF WK-CHILD > 0
              CALL "JSON-TYPE" USING WK-CHILD WK-TYPE
              EVALUATE WK-TYPE
                 WHEN 7
                    CONTINUE
                 WHEN 4
                    CALL "JSON-GET-INT" USING WK-CHILD WK-VAL WK-OK
                    IF WK-OK NOT = 1 OR WK-VAL <= 0 OR
                       WK-VAL > 2147483647
                       MOVE 1 TO WK-FAIL
                       MOVE "field `timeout_ms`: invalid value"
                         TO WK-ERRMSG
                       EXIT PARAGRAPH
                    END-IF
                    MOVE WK-VAL TO WK-TIMEOUT
                 WHEN OTHER
                    MOVE 1 TO WK-FAIL
                    MOVE "field `timeout_ms`: expected integer"
                      TO WK-ERRMSG
                    EXIT PARAGRAPH
              END-EVALUATE
           END-IF
           EXIT.

       WK-MKDIR.
           COMPUTE WK-HELPERS-DIRLEN = WK-LEADLEN + 8
           IF WK-HELPERS-DIRLEN > 4096
              MOVE 1 TO WK-FAIL
              MOVE "path too long" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           IF WK-LEADLEN > 0
              MOVE WK-LEAD(1:WK-LEADLEN)
                TO WK-HELPERS-DIR(1:WK-LEADLEN)
           END-IF
           STRING "/helpers" DELIMITED BY SIZE
             INTO WK-HELPERS-DIR(WK-LEADLEN + 1:8)
           END-STRING
           CALL "sp_mkdir" USING WK-HELPERS-DIR WK-HELPERS-DIRLEN
             WK-DIRMODE RETURNING WK-RC
           IF WK-RC NOT = 0 AND WK-RC NOT = 17
              MOVE 1 TO WK-FAIL
              MOVE "cannot create helpers directory" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           COMPUTE WK-THREAD-DIRLEN =
              WK-HELPERS-DIRLEN + 1 + WK-NAMELEN
           IF WK-THREAD-DIRLEN > 4096
              MOVE 1 TO WK-FAIL
              MOVE "path too long" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           MOVE WK-HELPERS-DIR(1:WK-HELPERS-DIRLEN)
             TO WK-THREAD-DIR(1:WK-HELPERS-DIRLEN)
           MOVE "/" TO WK-THREAD-DIR(WK-HELPERS-DIRLEN + 1:1)
           MOVE WK-NAME(1:WK-NAMELEN)
             TO WK-THREAD-DIR(WK-HELPERS-DIRLEN + 2:WK-NAMELEN)
           CALL "sp_mkdir" USING WK-THREAD-DIR WK-THREAD-DIRLEN
             WK-DIRMODE RETURNING WK-RC
           IF WK-RC NOT = 0 AND WK-RC NOT = 17
              MOVE 1 TO WK-FAIL
              MOVE "cannot create thread directory" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           COMPUTE WK-JOURNAL-PATHLEN = WK-THREAD-DIRLEN + 13
           IF WK-JOURNAL-PATHLEN > 4096
              MOVE 1 TO WK-FAIL
              MOVE "path too long" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           MOVE WK-THREAD-DIR(1:WK-THREAD-DIRLEN)
             TO WK-JOURNAL-PATH(1:WK-THREAD-DIRLEN)
           STRING "/journal.hlog" DELIMITED BY SIZE
             INTO WK-JOURNAL-PATH(WK-THREAD-DIRLEN + 1:13)
           END-STRING
           CALL "sp_file_exists" USING WK-JOURNAL-PATH
             WK-JOURNAL-PATHLEN WK-EXISTS RETURNING WK-RC
           IF WK-RC NOT = 0
              MOVE 1 TO WK-FAIL
              MOVE "cannot check journal" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           EXIT.

       WK-OPEN-TERMS.
           CALL "sp_wall_ms" USING WK-WALL-MS RETURNING WK-RC
           IF WK-RC NOT = 0
              MOVE 0 TO WK-WALL-MS
           END-IF
           MOVE WK-WALL-MS TO WK-NUM-VAL
           PERFORM WK-FMT-NUM
           MOVE SPACES TO WK-MID
           MOVE "m" TO WK-MID(1:1)
           MOVE WK-FMT-X2(1:WK-NUMLEN) TO WK-MID(2:WK-NUMLEN)
           COMPUTE WK-MIDLEN = WK-NUMLEN + 1
           IF WK-EXISTS = 1
              EXIT PARAGRAPH
           END-IF
           CALL "sp_sha256" USING WK-EMPTY WK-ZERO WK-THREAD-DIR
             WK-THREAD-DIRLEN WK-SHA
           MOVE WK-SHA(1:32) TO WK-THREAD-ID
      * Open record.
           MOVE 0 TO WK-PAYLOADLEN
           MOVE '{"kind":"open","thread":"' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           MOVE WK-THREAD-ID(1:32)
             TO WK-PAYLOAD(WK-PAYLOADLEN + 1:32)
           ADD 32 TO WK-PAYLOADLEN
           MOVE '","renderer":1,"unix_ms":' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           MOVE WK-WALL-MS TO WK-NUM-VAL
           PERFORM WK-APPEND-NUM
           MOVE ',"role":"' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           CALL "JSON-ESCAPE" USING WK-ROLE WK-ROLELEN WK-ESC
             WK-ESCMAX WK-ESCLEN WK-JERR
           PERFORM WK-ESC-APPEND-CHECK
           MOVE '"}' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM WK-APPEND-RECORD
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
      * Terms record.
           MOVE 0 TO WK-PAYLOADLEN
           MOVE '{"kind":"terms","folder":"' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           CALL "JSON-ESCAPE" USING WK-FOLDER WK-FOLDERLEN WK-ESC
             WK-ESCMAX WK-ESCLEN WK-JERR
           PERFORM WK-ESC-APPEND-CHECK
           MOVE '"' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-SYSTEM-PRESENT = 1
              MOVE ',"system":"' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
              CALL "JSON-ESCAPE" USING WK-SYSTEM WK-SYSTEMLEN
                WK-ESC WK-ESCMAX WK-ESCLEN WK-JERR
              PERFORM WK-ESC-APPEND-CHECK
              MOVE '"' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
           END-IF
           MOVE ',"reads":["' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           CALL "JSON-ESCAPE" USING WK-FOLDER WK-FOLDERLEN WK-ESC
             WK-ESCMAX WK-ESCLEN WK-JERR
           PERFORM WK-ESC-APPEND-CHECK
           MOVE '"],"route":{"name":"' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           CALL "JSON-ESCAPE" USING WK-R-NAME WK-R-NAMELEN
             WK-ESC WK-ESCMAX WK-ESCLEN WK-JERR
           PERFORM WK-ESC-APPEND-CHECK
           MOVE '","base_url":"' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           CALL "JSON-ESCAPE" USING WK-R-URL WK-R-URLLEN
             WK-ESC WK-ESCMAX WK-ESCLEN WK-JERR
           PERFORM WK-ESC-APPEND-CHECK
           MOVE '","model":"' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           CALL "JSON-ESCAPE" USING WK-R-MODEL WK-R-MODELLEN
             WK-ESC WK-ESCMAX WK-ESCLEN WK-JERR
           PERFORM WK-ESC-APPEND-CHECK
           MOVE '","billing":"' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           CALL "JSON-ESCAPE" USING WK-R-BILLING
             WK-R-BILLINGLEN WK-ESC WK-ESCMAX WK-ESCLEN WK-JERR
           PERFORM WK-ESC-APPEND-CHECK
           IF WK-R-EFFORT-PRESENT = 1
              MOVE '","effort":"' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
              CALL "JSON-ESCAPE" USING WK-R-EFFORT
                WK-R-EFFORTLEN WK-ESC WK-ESCMAX WK-ESCLEN
                WK-JERR
              PERFORM WK-ESC-APPEND-CHECK
           END-IF
           MOVE '"}}' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM WK-APPEND-RECORD
           EXIT.

       WK-SAY.
           MOVE 0 TO WK-PAYLOADLEN
           MOVE '{"kind":"say","text":"' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           CALL "JSON-ESCAPE" USING WK-TASK WK-TASKLEN WK-ESC
             WK-ESCMAX WK-ESCLEN WK-JERR
           PERFORM WK-ESC-APPEND-CHECK
           MOVE '","by":"lead"' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-GIVEN-PRESENT = 1
              MOVE ',"piped":"' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
              CALL "JSON-ESCAPE" USING WK-GIVEN WK-GIVENLEN
                WK-ESC WK-ESCMAX WK-ESCLEN WK-JERR
              PERFORM WK-ESC-APPEND-CHECK
              MOVE '"' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
           END-IF
           MOVE '}' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM WK-APPEND-RECORD
           EXIT.

       WK-CALL-MODEL.
      * Build the provider profile and hash it.
           MOVE 0 TO WK-PAYLOADLEN
           MOVE '{"route":{"base_url":"' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           CALL "JSON-ESCAPE" USING WK-R-URL WK-R-URLLEN
             WK-ESC WK-ESCMAX WK-ESCLEN WK-JERR
           PERFORM WK-ESC-APPEND-CHECK
           MOVE '","model":"' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           CALL "JSON-ESCAPE" USING WK-R-MODEL WK-R-MODELLEN
             WK-ESC WK-ESCMAX WK-ESCLEN WK-JERR
           PERFORM WK-ESC-APPEND-CHECK
           MOVE '","billing":"' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           CALL "JSON-ESCAPE" USING WK-R-BILLING
             WK-R-BILLINGLEN WK-ESC WK-ESCMAX WK-ESCLEN WK-JERR
           PERFORM WK-ESC-APPEND-CHECK
           IF WK-R-EFFORT-PRESENT = 1
              MOVE '","effort":"' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
              CALL "JSON-ESCAPE" USING WK-R-EFFORT
                WK-R-EFFORTLEN WK-ESC WK-ESCMAX WK-ESCLEN
                WK-JERR
              PERFORM WK-ESC-APPEND-CHECK
           END-IF
           MOVE '"' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-R-STREAM-PRESENT = 1
              EVALUATE WK-R-STREAM
                 WHEN 1
                    MOVE ',"stream":true' TO WK-CHUNK
                    PERFORM WK-APPEND-LIT
                 WHEN OTHER
                    MOVE ',"stream":false' TO WK-CHUNK
                    PERFORM WK-APPEND-LIT
              END-EVALUATE
           END-IF
           MOVE '},"messages":[{"role":"user","content":"'
             TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           CALL "JSON-ESCAPE" USING WK-TASK WK-TASKLEN WK-ESC
             WK-ESCMAX WK-ESCLEN WK-JERR
           PERFORM WK-ESC-APPEND-CHECK
           MOVE '"}],"timeout_ms":' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           MOVE WK-TIMEOUT TO WK-NUM-VAL
           PERFORM WK-APPEND-NUM
           MOVE '}' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           CALL "sp_sha256" USING WK-EMPTY WK-ZERO WK-PAYLOAD
             WK-PAYLOADLEN WK-PROFILE-SHA
           MOVE WK-PAYLOADLEN TO WK-PROFILELEN
           IF WK-PROFILELEN > 0
              MOVE WK-PAYLOAD(1:WK-PROFILELEN)
                TO WK-PROFILE(1:WK-PROFILELEN)
           END-IF
      * Intent record before the provider call.
           MOVE 0 TO WK-PAYLOADLEN
           MOVE '{"kind":"intent","id":"' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-MIDLEN > 0
              MOVE WK-MID(1:WK-MIDLEN)
                TO WK-PAYLOAD(WK-PAYLOADLEN + 1:WK-MIDLEN)
              ADD WK-MIDLEN TO WK-PAYLOADLEN
           END-IF
           MOVE '","effect":{"effect":"model",' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           MOVE '"api":"chat","base_url":"' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           CALL "JSON-ESCAPE" USING WK-R-URL WK-R-URLLEN
             WK-ESC WK-ESCMAX WK-ESCLEN WK-JERR
           PERFORM WK-ESC-APPEND-CHECK
           MOVE '","billing":"' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           CALL "JSON-ESCAPE" USING WK-R-BILLING
             WK-R-BILLINGLEN WK-ESC WK-ESCMAX WK-ESCLEN WK-JERR
           PERFORM WK-ESC-APPEND-CHECK
           MOVE '","system":null,"params":{"model":"' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           CALL "JSON-ESCAPE" USING WK-R-MODEL WK-R-MODELLEN
             WK-ESC WK-ESCMAX WK-ESCLEN WK-JERR
           PERFORM WK-ESC-APPEND-CHECK
           MOVE '"},"request_sha256":"' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           MOVE WK-PROFILE-SHA(1:64)
             TO WK-PAYLOAD(WK-PAYLOADLEN + 1:64)
           ADD 64 TO WK-PAYLOADLEN
           MOVE '","reserved":0}}' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM WK-APPEND-RECORD
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
      * Call the provider client in-process.
           MOVE 0 TO WK-OUTLEN WK-REQBODYLEN
           MOVE SPACES TO WK-PROV-ERR
           CALL "sp_now_ms" USING WK-NOW-BEGIN RETURNING WK-RC
           CALL "PROVIDER-CALL" USING WK-PROFILE WK-PROFILELEN
             WK-OUT WK-OUTMAX WK-OUTLEN WK-PROV-ERR
             WK-REQBODY WK-REQBODYMAX WK-REQBODYLEN
           CALL "sp_now_ms" USING WK-NOW-END RETURNING WK-RC
           COMPUTE WK-DURATION = WK-NOW-END - WK-NOW-BEGIN
           IF WK-DURATION < 0
              MOVE 0 TO WK-DURATION
           END-IF
           PERFORM WK-PARSE-REPLY
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM WK-BUILD-RECEIPT
           EXIT.

       WK-PARSE-REPLY.
           MOVE "no_reply" TO WK-STATUS-NAME
           MOVE 8 TO WK-STATUS-NAMELEN
           MOVE 0 TO WK-HTTP-PRESENT WK-HTTP-VAL
           MOVE 0 TO WK-RESP-MODEL-PRESENT WK-RESP-MODELLEN
           MOVE 0 TO WK-PROMPT-PRESENT WK-PROMPT-VAL
           MOVE 0 TO WK-COMPLETION-PRESENT WK-COMPLETION-VAL
           MOVE 0 TO WK-TEXTLEN
           MOVE "[]" TO WK-TOOLCALLS(1:2)
           MOVE 2 TO WK-TOOLCALLS-LEN
           MOVE 0 TO WK-ERROR-PRESENT WK-ERRORLEN
           MOVE 0 TO WK-AGAIN-PRESENT WK-AGAIN-VAL
           PERFORM WK-BILL-DEFAULT
           MOVE 0 TO WK-PROV-ROOT
           IF WK-OUTLEN > 0 AND WK-OUTLEN <= WK-OUTMAX
              MOVE SPACES TO WK-JERR
              CALL "JSON-PARSE" USING WK-OUT WK-OUTLEN
                WK-PROV-ROOT WK-JERR WK-JERRPOS
           END-IF
           IF WK-PROV-ROOT = 0
              PERFORM WK-REPLY-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING WK-PROV-ROOT WK-TYPE
           IF WK-TYPE NOT = 1
              PERFORM WK-REPLY-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE WK-PROV-ROOT TO WK-NODE
      * Status.
           MOVE "status" TO WK-KEY
           MOVE 6 TO WK-KEYLEN
           PERFORM WK-LOOKUP-KEY
           IF WK-CHILD > 0
              CALL "JSON-TYPE" USING WK-CHILD WK-TYPE
              IF WK-TYPE = 3
                 MOVE SPACES TO WK-JERR
                 MOVE 0 TO WK-STRLEN
                 CALL "JSON-GET-STRING" USING WK-CHILD WK-STR
                   WK-STRMAX WK-STRLEN WK-JERR
                 IF FUNCTION TRIM(WK-JERR) = SPACES AND
                    WK-STRLEN > 0
                    EVALUATE WK-STR(1:WK-STRLEN)
                       WHEN "completed"
                          MOVE "completed" TO WK-STATUS-NAME
                          MOVE 9 TO WK-STATUS-NAMELEN
                       WHEN "failed"
                          MOVE "failed" TO WK-STATUS-NAME
                          MOVE 6 TO WK-STATUS-NAMELEN
                       WHEN "busy"
                          MOVE "failed" TO WK-STATUS-NAME
                          MOVE 6 TO WK-STATUS-NAMELEN
                       WHEN "no_reply"
                          MOVE "no_reply" TO WK-STATUS-NAME
                          MOVE 8 TO WK-STATUS-NAMELEN
                       WHEN OTHER
                          MOVE "failed" TO WK-STATUS-NAME
                          MOVE 6 TO WK-STATUS-NAMELEN
                    END-EVALUATE
                 END-IF
              END-IF
           END-IF
      * HTTP status.
           MOVE "http_status" TO WK-KEY
           MOVE 11 TO WK-KEYLEN
           PERFORM WK-LOOKUP-KEY
           IF WK-CHILD > 0
              CALL "JSON-TYPE" USING WK-CHILD WK-TYPE
              IF WK-TYPE = 4
                 CALL "JSON-GET-INT" USING WK-CHILD WK-VAL WK-OK
                 IF WK-OK = 1 AND WK-VAL > 0 AND WK-VAL <= 65535
                    MOVE 1 TO WK-HTTP-PRESENT
                    MOVE WK-VAL TO WK-HTTP-VAL
                 END-IF
              END-IF
           END-IF
      * Response model.
           MOVE "response_model" TO WK-KEY
           MOVE 14 TO WK-KEYLEN
           PERFORM WK-LOOKUP-KEY
           IF WK-CHILD > 0
              CALL "JSON-TYPE" USING WK-CHILD WK-TYPE
              IF WK-TYPE = 3
                 MOVE SPACES TO WK-JERR
                 MOVE 0 TO WK-RESP-MODELLEN
                 CALL "JSON-GET-STRING" USING WK-CHILD WK-RESP-MODEL
                   WK-RESP-MODELMAX WK-RESP-MODELLEN WK-JERR
                 IF FUNCTION TRIM(WK-JERR) NOT = SPACES
                    MOVE 0 TO WK-RESP-MODELLEN
                 END-IF
                 IF WK-RESP-MODELLEN > 0
                    MOVE 1 TO WK-RESP-MODEL-PRESENT
                 END-IF
              END-IF
           END-IF
      * Text.
           MOVE "text" TO WK-KEY
           MOVE 4 TO WK-KEYLEN
           PERFORM WK-LOOKUP-KEY
           IF WK-CHILD > 0
              CALL "JSON-TYPE" USING WK-CHILD WK-TYPE
              IF WK-TYPE = 3
                 MOVE SPACES TO WK-JERR
                 MOVE 0 TO WK-TEXTLEN
                 CALL "JSON-GET-STRING" USING WK-CHILD WK-TEXT
                   WK-TEXTMAX WK-TEXTLEN WK-JERR
                 IF FUNCTION TRIM(WK-JERR) NOT = SPACES
                    MOVE 0 TO WK-TEXTLEN
                 END-IF
              END-IF
           END-IF
      * Tool calls.
           MOVE "tool_calls" TO WK-KEY
           MOVE 10 TO WK-KEYLEN
           PERFORM WK-LOOKUP-KEY
           IF WK-CHILD > 0
              CALL "JSON-TYPE" USING WK-CHILD WK-TYPE
              IF WK-TYPE = 2
                 MOVE SPACES TO WK-JERR
                 CALL "JSON-RAW" USING WK-CHILD WK-TOOLCALLS
                   WK-TOOLCALLSMAX WK-TOOLCALLS-LEN WK-JERR
                 IF FUNCTION TRIM(WK-JERR) NOT = SPACES OR
                    WK-TOOLCALLS-LEN < 1
                    MOVE "[]" TO WK-TOOLCALLS(1:2)
                    MOVE 2 TO WK-TOOLCALLS-LEN
                 END-IF
              END-IF
           END-IF
      * Token counts.
           MOVE "prompt_tokens" TO WK-KEY
           MOVE 13 TO WK-KEYLEN
           PERFORM WK-LOOKUP-KEY
           IF WK-CHILD > 0
              CALL "JSON-TYPE" USING WK-CHILD WK-TYPE
              IF WK-TYPE = 4
                 CALL "JSON-GET-INT" USING WK-CHILD WK-VAL WK-OK
                 IF WK-OK = 1 AND WK-VAL >= 0
                    MOVE 1 TO WK-PROMPT-PRESENT
                    MOVE WK-VAL TO WK-PROMPT-VAL
                 END-IF
              END-IF
           END-IF
           MOVE "completion_tokens" TO WK-KEY
           MOVE 17 TO WK-KEYLEN
           PERFORM WK-LOOKUP-KEY
           IF WK-CHILD > 0
              CALL "JSON-TYPE" USING WK-CHILD WK-TYPE
              IF WK-TYPE = 4
                 CALL "JSON-GET-INT" USING WK-CHILD WK-VAL WK-OK
                 IF WK-OK = 1 AND WK-VAL >= 0
                    MOVE 1 TO WK-COMPLETION-PRESENT
                    MOVE WK-VAL TO WK-COMPLETION-VAL
                 END-IF
              END-IF
           END-IF
      * Error.
           MOVE "error" TO WK-KEY
           MOVE 5 TO WK-KEYLEN
           PERFORM WK-LOOKUP-KEY
           IF WK-CHILD > 0
              CALL "JSON-TYPE" USING WK-CHILD WK-TYPE
              IF WK-TYPE = 3
                 MOVE SPACES TO WK-JERR
                 MOVE 0 TO WK-ERRORLEN
                 CALL "JSON-GET-STRING" USING WK-CHILD WK-ERROR
                   WK-ERRORMAX WK-ERRORLEN WK-JERR
                 IF FUNCTION TRIM(WK-JERR) = SPACES
                    MOVE 1 TO WK-ERROR-PRESENT
                 ELSE
                    MOVE 0 TO WK-ERRORLEN
                 END-IF
              END-IF
           END-IF
      * Retry delay.
           MOVE "again_in" TO WK-KEY
           MOVE 8 TO WK-KEYLEN
           PERFORM WK-LOOKUP-KEY
           IF WK-CHILD > 0
              CALL "JSON-TYPE" USING WK-CHILD WK-TYPE
              IF WK-TYPE = 4
                 CALL "JSON-GET-INT" USING WK-CHILD WK-VAL WK-OK
                 IF WK-OK = 1 AND WK-VAL >= 0
                    MOVE 1 TO WK-AGAIN-PRESENT
                    MOVE WK-VAL TO WK-AGAIN-VAL
                 END-IF
              END-IF
           END-IF
      * Billing.
           MOVE "billing" TO WK-KEY
           MOVE 7 TO WK-KEYLEN
           PERFORM WK-LOOKUP-KEY
           IF WK-CHILD > 0
              CALL "JSON-TYPE" USING WK-CHILD WK-TYPE
              IF WK-TYPE = 1
                 MOVE WK-CHILD TO WK-BILL-NODE
                 PERFORM WK-PARSE-BILLING
              END-IF
           END-IF
           EXIT.

       WK-REPLY-FAIL.
           MOVE 1 TO WK-ERROR-PRESENT
           MOVE SPACES TO WK-ERROR
           MOVE 0 TO WK-ERRORLEN
           PERFORM VARYING WK-I FROM 512 BY -1
              UNTIL WK-I < 1
              IF WK-PROV-ERR(WK-I:1) NOT = SPACE
                 MOVE WK-I TO WK-ERRORLEN
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF WK-ERRORLEN > 0
              IF WK-ERRORLEN > WK-ERRORMAX
                 MOVE WK-ERRORMAX TO WK-ERRORLEN
              END-IF
              MOVE WK-PROV-ERR(1:WK-ERRORLEN)
                TO WK-ERROR(1:WK-ERRORLEN)
           ELSE
              MOVE "invalid provider reply" TO WK-ERROR
              MOVE 22 TO WK-ERRORLEN
           END-IF
           EXIT.

       WK-PARSE-BILLING.
           MOVE WK-BILL-NODE TO WK-NODE
           MOVE "status" TO WK-KEY
           MOVE 6 TO WK-KEYLEN
           PERFORM WK-LOOKUP-KEY
           IF WK-CHILD = 0
              PERFORM WK-BILL-DEFAULT
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING WK-CHILD WK-TYPE
           IF WK-TYPE NOT = 3
              PERFORM WK-BILL-DEFAULT
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO WK-JERR
           MOVE 0 TO WK-STRLEN
           CALL "JSON-GET-STRING" USING WK-CHILD WK-STR
             WK-STRMAX WK-STRLEN WK-JERR
           IF FUNCTION TRIM(WK-JERR) NOT = SPACES OR
              WK-STRLEN = 0
              PERFORM WK-BILL-DEFAULT
              EXIT PARAGRAPH
           END-IF
           EVALUATE WK-STR(1:WK-STRLEN)
              WHEN "settled"
                 PERFORM WK-BILL-SETTLED
              WHEN "verified_zero"
                 PERFORM WK-BILL-VERIFIED-ZERO
              WHEN "unknown"
                 PERFORM WK-BILL-UNKNOWN
              WHEN "not_metered"
                 PERFORM WK-BILL-NOT-METERED
              WHEN OTHER
                 PERFORM WK-BILL-DEFAULT
           END-EVALUATE
           EXIT.

       WK-BILL-DEFAULT.
           MOVE SPACES TO WK-BILL-REASON WK-BILL-COST-RAW
           MOVE 0 TO WK-BILL-REASONLEN WK-BILL-COST-RAWLEN
           IF WK-R-BILLINGLEN = 5 AND
              WK-R-BILLING(1:5) = "local"
              MOVE "verified_zero" TO WK-BILL-STATUS
              MOVE 13 TO WK-BILL-STATUSLEN
              MOVE "local_route" TO WK-BILL-REASON
              MOVE 11 TO WK-BILL-REASONLEN
              EXIT PARAGRAPH
           END-IF
           IF WK-R-BILLINGLEN = 12 AND
              WK-R-BILLING(1:12) = "subscription"
              MOVE "not_metered" TO WK-BILL-STATUS
              MOVE 11 TO WK-BILL-STATUSLEN
              EXIT PARAGRAPH
           END-IF
           MOVE "unknown" TO WK-BILL-STATUS
           MOVE 7 TO WK-BILL-STATUSLEN
           MOVE "missing_usage_cost" TO WK-BILL-REASON
           MOVE 18 TO WK-BILL-REASONLEN
           EXIT.

       WK-BILL-UNKNOWN-DEFAULT.
           MOVE "unknown" TO WK-BILL-STATUS
           MOVE 7 TO WK-BILL-STATUSLEN
           MOVE "missing_usage_cost" TO WK-BILL-REASON
           MOVE 18 TO WK-BILL-REASONLEN
           MOVE SPACES TO WK-BILL-COST-RAW
           MOVE 0 TO WK-BILL-COST-RAWLEN
           EXIT.

       WK-BILL-SETTLED.
           MOVE WK-BILL-NODE TO WK-NODE
           MOVE "cost_picos" TO WK-KEY
           MOVE 10 TO WK-KEYLEN
           PERFORM WK-LOOKUP-KEY
           IF WK-CHILD = 0
              PERFORM WK-BILL-UNKNOWN-DEFAULT
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING WK-CHILD WK-TYPE
           EVALUATE WK-TYPE
              WHEN 4
                 CALL "JSON-GET-INT" USING WK-CHILD WK-VAL WK-OK
                 IF WK-OK NOT = 1 OR WK-VAL < 0
                    PERFORM WK-BILL-UNKNOWN-DEFAULT
                    EXIT PARAGRAPH
                 END-IF
              WHEN 3
                 CONTINUE
              WHEN OTHER
                 PERFORM WK-BILL-UNKNOWN-DEFAULT
                 EXIT PARAGRAPH
           END-EVALUATE
           MOVE SPACES TO WK-JERR
           CALL "JSON-RAW" USING WK-CHILD WK-BILL-COST-RAW
             WK-BILL-COST-MAX WK-BILL-COST-RAWLEN WK-JERR
           IF FUNCTION TRIM(WK-JERR) NOT = SPACES OR
              WK-BILL-COST-RAWLEN < 1
              PERFORM WK-BILL-UNKNOWN-DEFAULT
              EXIT PARAGRAPH
           END-IF
           IF WK-TYPE = 3 AND WK-BILL-COST-RAWLEN < 3
              PERFORM WK-BILL-UNKNOWN-DEFAULT
              EXIT PARAGRAPH
           END-IF
           MOVE "settled" TO WK-BILL-STATUS
           MOVE 7 TO WK-BILL-STATUSLEN
           MOVE SPACES TO WK-BILL-REASON
           MOVE 0 TO WK-BILL-REASONLEN
           EXIT.

       WK-BILL-VERIFIED-ZERO.
           MOVE "verified_zero" TO WK-BILL-STATUS
           MOVE 13 TO WK-BILL-STATUSLEN
           MOVE SPACES TO WK-BILL-REASON WK-BILL-COST-RAW
           MOVE 0 TO WK-BILL-REASONLEN WK-BILL-COST-RAWLEN
           MOVE WK-BILL-NODE TO WK-NODE
           MOVE "reason" TO WK-KEY
           MOVE 6 TO WK-KEYLEN
           PERFORM WK-LOOKUP-KEY
           IF WK-CHILD = 0
              MOVE "local_route" TO WK-BILL-REASON
              MOVE 11 TO WK-BILL-REASONLEN
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING WK-CHILD WK-TYPE
           IF WK-TYPE NOT = 3
              MOVE "local_route" TO WK-BILL-REASON
              MOVE 11 TO WK-BILL-REASONLEN
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO WK-JERR
           MOVE 0 TO WK-BILL-REASONLEN
           CALL "JSON-GET-STRING" USING WK-CHILD WK-BILL-REASON
             WK-BILL-REASONMAX WK-BILL-REASONLEN WK-JERR
           IF FUNCTION TRIM(WK-JERR) NOT = SPACES OR
              WK-BILL-REASONLEN < 1
              MOVE SPACES TO WK-BILL-REASON
              MOVE "local_route" TO WK-BILL-REASON
              MOVE 11 TO WK-BILL-REASONLEN
           END-IF
           EXIT.

       WK-BILL-UNKNOWN.
           MOVE "unknown" TO WK-BILL-STATUS
           MOVE 7 TO WK-BILL-STATUSLEN
           MOVE SPACES TO WK-BILL-REASON WK-BILL-COST-RAW
           MOVE 0 TO WK-BILL-REASONLEN WK-BILL-COST-RAWLEN
           MOVE WK-BILL-NODE TO WK-NODE
           MOVE "reason" TO WK-KEY
           MOVE 6 TO WK-KEYLEN
           PERFORM WK-LOOKUP-KEY
           IF WK-CHILD = 0
              MOVE "missing_usage_cost" TO WK-BILL-REASON
              MOVE 18 TO WK-BILL-REASONLEN
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING WK-CHILD WK-TYPE
           IF WK-TYPE NOT = 3
              MOVE "missing_usage_cost" TO WK-BILL-REASON
              MOVE 18 TO WK-BILL-REASONLEN
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO WK-JERR
           MOVE 0 TO WK-BILL-REASONLEN
           CALL "JSON-GET-STRING" USING WK-CHILD WK-BILL-REASON
             WK-BILL-REASONMAX WK-BILL-REASONLEN WK-JERR
           IF FUNCTION TRIM(WK-JERR) NOT = SPACES OR
              WK-BILL-REASONLEN < 1
              MOVE SPACES TO WK-BILL-REASON
              MOVE "missing_usage_cost" TO WK-BILL-REASON
              MOVE 18 TO WK-BILL-REASONLEN
           END-IF
           EXIT.

       WK-BILL-NOT-METERED.
           MOVE "not_metered" TO WK-BILL-STATUS
           MOVE 11 TO WK-BILL-STATUSLEN
           MOVE SPACES TO WK-BILL-REASON WK-BILL-COST-RAW
           MOVE 0 TO WK-BILL-REASONLEN WK-BILL-COST-RAWLEN
           EXIT.

       WK-BUILD-RECEIPT.
           MOVE 0 TO WK-PAYLOADLEN
           MOVE '{"kind":"receipt","id":"' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-MIDLEN > 0
              MOVE WK-MID(1:WK-MIDLEN)
                TO WK-PAYLOAD(WK-PAYLOADLEN + 1:WK-MIDLEN)
              ADD WK-MIDLEN TO WK-PAYLOADLEN
           END-IF
           MOVE '","duration_ms":' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           MOVE WK-DURATION TO WK-NUM-VAL
           PERFORM WK-APPEND-NUM
           MOVE ',"outcome":{"outcome":"model","status":"'
             TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-STATUS-NAMELEN > 0
              MOVE WK-STATUS-NAME(1:WK-STATUS-NAMELEN)
                TO WK-PAYLOAD(WK-PAYLOADLEN + 1:WK-STATUS-NAMELEN)
              ADD WK-STATUS-NAMELEN TO WK-PAYLOADLEN
           END-IF
           MOVE '","http_status":' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-HTTP-PRESENT = 1
              MOVE WK-HTTP-VAL TO WK-NUM-VAL
              PERFORM WK-APPEND-NUM
           ELSE
              MOVE 'null' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
           END-IF
           MOVE ',"response_provider":null,' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           MOVE '"response_model":' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-RESP-MODEL-PRESENT = 1
              MOVE '"' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
              CALL "JSON-ESCAPE" USING WK-RESP-MODEL
                WK-RESP-MODELLEN WK-ESC WK-ESCMAX WK-ESCLEN
                WK-JERR
              PERFORM WK-ESC-APPEND-CHECK
              MOVE '"' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
           ELSE
              MOVE 'null' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
           END-IF
           MOVE ',"response_id":null,"prompt_tokens":'
             TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-PROMPT-PRESENT = 1
              MOVE WK-PROMPT-VAL TO WK-NUM-VAL
              PERFORM WK-APPEND-NUM
           ELSE
              MOVE 'null' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
           END-IF
           MOVE ',"cached_tokens":null,' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           MOVE '"completion_tokens":' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-COMPLETION-PRESENT = 1
              MOVE WK-COMPLETION-VAL TO WK-NUM-VAL
              PERFORM WK-APPEND-NUM
           ELSE
              MOVE 'null' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
           END-IF
           MOVE ',"reasoning_tokens":null,"billing":' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           EVALUATE TRUE
              WHEN WK-BILL-STATUSLEN = 7 AND
                   WK-BILL-STATUS(1:7) = "settled"
                 MOVE '{"status":"settled","cost_picos":'
                   TO WK-CHUNK
                 PERFORM WK-APPEND-LIT
                 IF WK-BILL-COST-RAWLEN > 0
                    MOVE WK-BILL-COST-RAW(1:WK-BILL-COST-RAWLEN)
                      TO WK-ESC(1:WK-BILL-COST-RAWLEN)
                    MOVE WK-BILL-COST-RAWLEN TO WK-ESCLEN
                    PERFORM WK-APPEND-ESC
                 ELSE
                    MOVE '0' TO WK-CHUNK
                    PERFORM WK-APPEND-LIT
                 END-IF
                 MOVE '}' TO WK-CHUNK
                 PERFORM WK-APPEND-LIT
              WHEN WK-BILL-STATUSLEN = 13 AND
                   WK-BILL-STATUS(1:13) = "verified_zero"
                 MOVE '{"status":"verified_zero","reason":"'
                   TO WK-CHUNK
                 PERFORM WK-APPEND-LIT
                 CALL "JSON-ESCAPE" USING WK-BILL-REASON
                   WK-BILL-REASONLEN WK-ESC WK-ESCMAX WK-ESCLEN
                   WK-JERR
                 PERFORM WK-ESC-APPEND-CHECK
                 MOVE '"}' TO WK-CHUNK
                 PERFORM WK-APPEND-LIT
              WHEN WK-BILL-STATUSLEN = 7 AND
                   WK-BILL-STATUS(1:7) = "unknown"
                 MOVE '{"status":"unknown","reason":"' TO WK-CHUNK
                 PERFORM WK-APPEND-LIT
                 CALL "JSON-ESCAPE" USING WK-BILL-REASON
                   WK-BILL-REASONLEN WK-ESC WK-ESCMAX WK-ESCLEN
                   WK-JERR
                 PERFORM WK-ESC-APPEND-CHECK
                 MOVE '"}' TO WK-CHUNK
                 PERFORM WK-APPEND-LIT
              WHEN OTHER
                 MOVE '{"status":"not_metered"}' TO WK-CHUNK
                 PERFORM WK-APPEND-LIT
           END-EVALUATE
           MOVE ',"text":"' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           CALL "JSON-ESCAPE" USING WK-TEXT WK-TEXTLEN WK-ESC
             WK-ESCMAX WK-ESCLEN WK-JERR
           PERFORM WK-ESC-APPEND-CHECK
           MOVE '","tool_calls":' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-TOOLCALLS-LEN > 0
              MOVE WK-TOOLCALLS(1:WK-TOOLCALLS-LEN)
                TO WK-ESC(1:WK-TOOLCALLS-LEN)
              MOVE WK-TOOLCALLS-LEN TO WK-ESCLEN
              PERFORM WK-APPEND-ESC
           END-IF
           MOVE ',"raw":"{}","error":' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-ERROR-PRESENT = 1
              MOVE '"' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
              CALL "JSON-ESCAPE" USING WK-ERROR WK-ERRORLEN
                WK-ESC WK-ESCMAX WK-ESCLEN WK-JERR
              PERFORM WK-ESC-APPEND-CHECK
              MOVE '"' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
           ELSE
              MOVE 'null' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
           END-IF
           IF WK-AGAIN-PRESENT = 1
              MOVE ',"again_in":' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
              MOVE WK-AGAIN-VAL TO WK-NUM-VAL
              PERFORM WK-APPEND-NUM
           END-IF
           MOVE '}}' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM WK-APPEND-RECORD
           EXIT.

       WK-APPEND-RECORD.
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO WK-SHA WK-ERRBUF
           CALL "JOURNAL-APPEND" USING WK-THREAD-DIR
             WK-THREAD-DIRLEN WK-PAYLOAD WK-PAYLOADLEN
             WK-SHA WK-ERRBUF
           IF FUNCTION TRIM(WK-ERRBUF) NOT = SPACES
              MOVE 1 TO WK-FAIL
              MOVE SPACES TO WK-ERRMSG
              STRING "journal append failed: "
                FUNCTION TRIM(WK-ERRBUF)
                DELIMITED BY SIZE INTO WK-ERRMSG
              END-STRING
           END-IF
           EXIT.

       WK-FMT-NUM.
           MOVE WK-NUM-VAL TO WK-FMT-D
           MOVE WK-FMT-D TO WK-FMT-X
           MOVE FUNCTION TRIM(WK-FMT-X) TO WK-FMT-X2
           MOVE 0 TO WK-NUMLEN
           PERFORM VARYING WK-I FROM 1 BY 1 UNTIL WK-I > 18
              IF WK-FMT-X2(WK-I:1) = SPACE
                 EXIT PERFORM
              END-IF
              ADD 1 TO WK-NUMLEN
           END-PERFORM
           EXIT.

       WK-APPEND-NUM.
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM WK-FMT-NUM
           IF WK-PAYLOADLEN + WK-NUMLEN > 4194304
              MOVE 1 TO WK-FAIL
              MOVE "journal record too large" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           IF WK-NUMLEN > 0
              MOVE WK-FMT-X2(1:WK-NUMLEN)
                TO WK-PAYLOAD(WK-PAYLOADLEN + 1:WK-NUMLEN)
              ADD WK-NUMLEN TO WK-PAYLOADLEN
           END-IF
           EXIT.

       WK-APPEND-LIT.
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO WK-CHUNKLEN
           PERFORM VARYING WK-I FROM 1024 BY -1
              UNTIL WK-I < 1
              IF WK-CHUNK(WK-I:1) NOT = SPACE
                 MOVE WK-I TO WK-CHUNKLEN
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF WK-PAYLOADLEN + WK-CHUNKLEN > 4194304
              MOVE 1 TO WK-FAIL
              MOVE "journal record too large" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           IF WK-CHUNKLEN > 0
              MOVE WK-CHUNK(1:WK-CHUNKLEN)
                TO WK-PAYLOAD(WK-PAYLOADLEN + 1:WK-CHUNKLEN)
              ADD WK-CHUNKLEN TO WK-PAYLOADLEN
           END-IF
           EXIT.

       WK-APPEND-ESC.
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF WK-PAYLOADLEN + WK-ESCLEN > 4194304
              MOVE 1 TO WK-FAIL
              MOVE "journal record too large" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           IF WK-ESCLEN > 0
              MOVE WK-ESC(1:WK-ESCLEN)
                TO WK-PAYLOAD(WK-PAYLOADLEN + 1:WK-ESCLEN)
              ADD WK-ESCLEN TO WK-PAYLOADLEN
           END-IF
           EXIT.

       WK-ESC-APPEND-CHECK.
           IF FUNCTION TRIM(WK-JERR) NOT = SPACES
              MOVE 1 TO WK-FAIL
              MOVE "cannot escape string" TO WK-ERRMSG
           ELSE
              PERFORM WK-APPEND-ESC
           END-IF
           EXIT.

       END PROGRAM WORKER.
