       IDENTIFICATION DIVISION.
       PROGRAM-ID. RESULT.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 RS-BEGUN PIC S9(4) COMP-5.
       01 RS-PAYLOADMAX PIC S9(9) COMP-5 VALUE 4194304.
       01 RS-PAYLOADLEN PIC S9(9) COMP-5.
       01 RS-STOPPED-FLAG PIC S9(4) COMP-5.
       01 RS-FIELD-NAME PIC X(64).
       01 RS-FIELD-NAMELEN PIC S9(9) COMP-5.
       01 RS-START PIC S9(9) COMP-5.
       01 RS-PAYLOAD PIC X(4194304).
       01 RS-STR PIC X(1048576).
       01 RS-STRMAX PIC S9(9) COMP-5 VALUE 1048576.
       01 RS-STRLEN PIC S9(9) COMP-5.
       01 RS-STR2 PIC X(1048576).
       01 RS-STR2LEN PIC S9(9) COMP-5.
       01 RS-ESC PIC X(1048576).
       01 RS-ESCLEN PIC S9(9) COMP-5.
       01 RS-ESCMAX PIC S9(9) COMP-5 VALUE 1048576.
       01 RS-RESULT PIC X(1048576).
       01 RS-RESLEN PIC S9(9) COMP-5.
       01 RS-ERR PIC X(512).
       01 RS-DIR PIC X(4096).
       01 RS-DIRLEN PIC S9(9) COMP-5.
       01 RS-TAILCODE PIC S9(4) COMP-5.
       01 RS-TAILOFF PIC S9(18) COMP-5.
       01 RS-TAILDETAIL PIC X(512).
       01 RS-COUNT PIC S9(9) COMP-5.
       01 RS-IDX PIC S9(9) COMP-5.
       01 RS-IDX2 PIC S9(9) COMP-5.
       01 RS-KIND PIC S9(4) COMP-5.
       01 RS-NODE PIC S9(9) COMP-5.
       01 RS-ROOT PIC S9(9) COMP-5.
       01 RS-CHILD PIC S9(9) COMP-5.
       01 RS-CHILD2 PIC S9(9) COMP-5.
       01 RS-SAVE1 PIC S9(9) COMP-5.
       01 RS-KEY PIC X(256).
       01 RS-KEYLEN PIC S9(9) COMP-5.
       01 RS-VAL PIC S9(18) COMP-5.
       01 RS-OK PIC S9(9) COMP-5.
       01 RS-TYPE PIC S9(9) COMP-5.
       01 RS-CNT PIC S9(9) COMP-5.
       01 RS-I PIC S9(9) COMP-5.
       01 RS-J PIC S9(9) COMP-5.
       01 RS-K PIC S9(9) COMP-5.
       01 RS-CH PIC X.
       01 RS-ORD PIC S9(9) COMP-5.
       01 RS-JERR PIC X(32).
       01 RS-JERRPOS PIC S9(9) COMP-5.
       01 RS-FMT-VAL PIC 9(18) COMP-5.
       01 RS-FMT-D PIC Z(17)9.
       01 RS-FMT-X PIC X(18).
       01 RS-FMT-X2 PIC X(18).
       01 RS-FMT-X3 PIC X(18).
       01 RS-FMT-X4 PIC X(18).
       01 RS-LENBUF PIC X(4096).
       01 RS-LENBUF-LEN PIC S9(9) COMP-5.
       01 RS-NS-CNT PIC S9(9) COMP-5.
       01 RS-NS.
          05 RS-NSR OCCURS 8192.
             10 RS-NS-ID PIC X(256).
             10 RS-NS-LEN PIC S9(9) COMP-5.
       01 RS-RID-CNT PIC S9(9) COMP-5.
       01 RS-RIDS.
          05 RS-RIDR OCCURS 8192.
             10 RS-RID-ID PIC X(256).
             10 RS-RID-LEN PIC S9(9) COMP-5.
       01 RS-OPEN-CNT PIC S9(9) COMP-5.
       01 RS-OPEN-TYPE PIC S9(4) COMP-5.
       01 RS-OPEN-PAYER PIC S9(4) COMP-5.
       01 RS-OPEN.
          05 RS-OPENR OCCURS 1024.
             10 RS-OP-ID PIC X(256).
             10 RS-OP-LEN PIC S9(9) COMP-5.
             10 RS-OP-TYPE PIC S9(4) COMP-5.
             10 RS-OP-PAYER PIC S9(4) COMP-5.
       01 RS-ACTIVE-ASK PIC S9(4) COMP-5.
       01 RS-ASK-TITLE PIC X(1024).
       01 RS-ASK-TITLELEN PIC S9(9) COMP-5.
       01 RS-ASKED PIC S9(4) COMP-5.
       01 RS-OVER PIC S9(4) COMP-5.
       01 RS-NOTED PIC S9(4) COMP-5.
       01 RS-LAST-STATE PIC S9(4) COMP-5.
       01 RS-LAST-WHY PIC X(2048).
       01 RS-LAST-WHYLEN PIC S9(9) COMP-5.
       01 RS-LAST-BYUSER PIC S9(4) COMP-5.
       01 RS-STATE-CODE PIC S9(4) COMP-5.
       01 RS-STATE-NAME PIC X(16).
       01 RS-WHY-BUF PIC X(4096).
       01 RS-WHYLEN PIC S9(9) COMP-5.
       01 RS-BYUSER PIC S9(4) COMP-5.
       01 RS-PROB-PRESENT PIC S9(4) COMP-5.
       01 RS-PROB PIC X(2048).
       01 RS-PROB-LEN PIC S9(9) COMP-5.
       01 RS-ERR-IN PIC X(4096).
       01 RS-ERR-INLEN PIC S9(9) COMP-5.
       01 RS-ERR-OUT PIC X(4096).
       01 RS-ERR-OUTLEN PIC S9(9) COMP-5.
       01 RS-PLAIN-FLAG PIC S9(4) COMP-5.
       01 RS-CODE-OK PIC S9(4) COMP-5.
       01 RS-ROLE PIC X(256).
       01 RS-ROLELEN PIC S9(9) COMP-5.
       01 RS-MODEL PIC X(512).
       01 RS-MODELLEN PIC S9(9) COMP-5.
       01 RS-EFFORT PIC X(256).
       01 RS-EFFORTLEN PIC S9(9) COMP-5.
       01 RS-EFFORT-PRESENT PIC S9(4) COMP-5.
       01 RS-BILLING PIC X(32).
       01 RS-BILLINGLEN PIC S9(9) COMP-5.
       01 RS-OUTSIDE PIC S9(4) COMP-5.
       01 RS-REQUESTS PIC S9(9) COMP-5.
       01 RS-SEARCHES PIC S9(9) COMP-5.
       01 RS-UNKNOWN PIC S9(9) COMP-5.
       01 RS-SETTLED PIC 9(30) COMP-3.
       01 RS-COST PIC X(256).
       01 RS-COSTLEN PIC S9(9) COMP-5.
       01 RS-ASKED-MODELS PIC S9(9) COMP-5.
       01 RS-HAS-ANSWER PIC S9(4) COMP-5.
       01 RS-ANSWER PIC X(1048576).
       01 RS-ANSWERLEN PIC S9(9) COMP-5.
       01 RS-OMITTED PIC S9(18) COMP-5.
       01 RS-OMITTED-PRESENT PIC S9(4) COMP-5.
       01 RS-SEARCHED-JSON PIC X(1048576).
       01 RS-SEARCHED-LEN PIC S9(9) COMP-5.
       01 RS-SEARCHED-COUNT PIC S9(9) COMP-5.
       01 RS-SOURCES-JSON PIC X(1048576).
       01 RS-SOURCES-LEN PIC S9(9) COMP-5.
       01 RS-SOURCES-COUNT PIC S9(9) COMP-5.
       01 RS-SAID-RAW PIC X(4096).
       01 RS-SAID-RAWLEN PIC S9(9) COMP-5.
       01 RS-SAID PIC X(4096).
       01 RS-SAIDLEN PIC S9(9) COMP-5.
       01 RS-ISSTDERR PIC S9(4) COMP-5.
       01 RS-BEFORE PIC S9(9) COMP-5.
       01 RS-NAME PIC X(256).
       01 RS-NAMELEN PIC S9(9) COMP-5.
       01 RS-JOB-ROLE PIC X(256).
       01 RS-JOB-ROLELEN PIC S9(9) COMP-5.
       01 RS-DURATION PIC S9(18) COMP-5.
       01 RS-DURPRESENT PIC S9(4) COMP-5.
       01 RS-TMP-LINE PIC X(4096).
       01 RS-TMP-LINELEN PIC S9(9) COMP-5.
       01 RS-LINE-START PIC S9(9) COMP-5.
       01 RS-LINE-END PIC S9(9) COMP-5.
       01 RS-TRIM-S PIC S9(9) COMP-5.
       01 RS-TRIM-E PIC S9(9) COMP-5.
       01 RS-TRIM-LEN PIC S9(9) COMP-5.
       01 RS-UTF8-END PIC S9(9) COMP-5.
       01 RS-PICOS PIC 9(30) COMP-3.
       01 RS-PICOS-WHOLE PIC 9(18) COMP-5.
       01 RS-PICOS-FRAC PIC 9(12) COMP-5.
       01 RS-FRAC-STR PIC X(12).
       01 RS-WHOLE-STR PIC X(18).
       01 RS-PLAN PIC S9(4) COMP-5.
       01 RS-PART-1 PIC X(256).
       01 RS-PART-1LEN PIC S9(9) COMP-5.
       01 RS-PART-2 PIC X(256).
       01 RS-PART-2LEN PIC S9(9) COMP-5.
       01 RS-PART-3 PIC X(256).
       01 RS-PART-3LEN PIC S9(9) COMP-5.
       01 RS-NEED-COMMA PIC S9(4) COMP-5.
       01 RS-COST-SETTLED-NONZERO PIC S9(4) COMP-5.
       01 RS-BILL-STATUS PIC X(64).
       01 RS-BILL-STATUSLEN PIC S9(9) COMP-5.
       01 RS-COST-RAW PIC X(128).
       01 RS-COST-RAWLEN PIC S9(9) COMP-5.
       01 RS-STATUS PIC X(64).
       01 RS-STATUSLEN PIC S9(9) COMP-5.
       01 RS-HTTP-PRESENT PIC S9(4) COMP-5.
       01 RS-HTTP-VAL PIC S9(18) COMP-5.
       01 RS-ERROR-PRESENT PIC S9(4) COMP-5.
       01 RS-ERROR-STR PIC X(4096).
       01 RS-ERROR-LEN PIC S9(9) COMP-5.
       01 RS-TEXT-PRESENT PIC S9(4) COMP-5.
       01 RS-TOOLCALLS PIC S9(9) COMP-5.
       01 RS-AGAIN-PRESENT PIC S9(4) COMP-5.
       01 RS-TEXT-TRIM-START PIC S9(9) COMP-5.
       01 RS-TEXT-TRIM-END PIC S9(9) COMP-5.
       01 RS-ANSLEN PIC S9(9) COMP-5.
       01 RS-SEARCH-Q-COUNT PIC S9(9) COMP-5.
       01 RS-SEARCH-Q-IDX PIC S9(9) COMP-5.
       01 RS-SEARCH-Q-NODE PIC S9(9) COMP-5.
       01 RS-SEARCH-BY PIC X(256).
       01 RS-SEARCH-BYLEN PIC S9(9) COMP-5.
       01 RS-SEARCH-PAGES PIC S9(9) COMP-5.
       01 RS-SEARCH-SHARED PIC S9(4) COMP-5.
       01 RS-SEARCH-ERR-PRESENT PIC S9(4) COMP-5.
       01 RS-SEARCH-ERR PIC X(4096).
       01 RS-SEARCH-ERRLEN PIC S9(9) COMP-5.
       01 RS-DEBUG-OUT PIC X(8192).
       01 RS-DEBUG-LEN PIC S9(9) COMP-5.
       01 RS-DEBUG-IN PIC X(1048576).
       01 RS-DEBUG-INLEN PIC S9(9) COMP-5.
       01 RS-DEBUG-I PIC S9(9) COMP-5.
       01 RS-DEBUG-ORD PIC S9(9) COMP-5.
       01 RS-QUERY-JOINED PIC X(65536).
       01 RS-QUERY-JOINEDLEN PIC S9(9) COMP-5.
       01 RS-QUERY-FIRST PIC S9(4) COMP-5.
       01 RS-OUT-JSON PIC X(1048576).
       01 RS-OUT-JSONLEN PIC S9(9) COMP-5.
       01 RS-OUT-MAX PIC S9(9) COMP-5 VALUE 1048576.
       01 RS-APPEND-LEN PIC S9(9) COMP-5.
       01 RS-WHY-PRESENT PIC S9(4) COMP-5.
       01 RS-ANSWER-PRESENT PIC S9(4) COMP-5.
       01 RS-UNFINISHED-PRESENT PIC S9(4) COMP-5.
       01 RS-WORDS PIC X(1048576).
       01 RS-WORDSLEN PIC S9(9) COMP-5.
       01 RS-WORDS-PRESENT PIC S9(4) COMP-5.
       01 RS-TERMS-FOUND PIC S9(4) COMP-5.
       01 RS-SEARCH-PRICE PIC 9(30) COMP-3.
       01 RS-SEARCH-PRICE-OK PIC S9(4) COMP-5.
       01 RS-OPEN-MODEL-API PIC X(32).
       01 RS-OPEN-MODEL-APILEN PIC S9(9) COMP-5.
       01 RS-PAYER-CODE PIC S9(4) COMP-5.
       01 RS-TERMS-PAYER PIC S9(4) COMP-5.
       01 RS-ITEM-NODE PIC S9(9) COMP-5.
       01 RS-ARRAY-NODE PIC S9(9) COMP-5.
       01 RS-ARRAY-CNT PIC S9(9) COMP-5.
       01 RS-ARRAY-IDX PIC S9(9) COMP-5.
       01 RS-SAVE-IDX PIC S9(9) COMP-5.
       01 RS-NOTE-PRESENT PIC S9(4) COMP-5.
       01 RS-ID-STR PIC X(256).
       01 RS-ID-LEN PIC S9(9) COMP-5.
       01 RS-OUTCOME-TYPE PIC S9(4) COMP-5.
       01 RS-INTENT-EFFECT PIC X(32).
       01 RS-INTENT-EFFECTLEN PIC S9(9) COMP-5.
       01 RS-ID-FOUND PIC S9(4) COMP-5.
       01 RS-PENDING-FOUND PIC S9(4) COMP-5.
       LINKAGE SECTION.
       01 L-DIR PIC X(4096).
       01 L-DIRLEN PIC S9(9) COMP-5.
       01 L-ERR PIC X(512).
       01 L-STATE PIC X(16).
       01 L-WHY PIC X(4096).
       01 L-WHYLEN PIC S9(9) COMP-5.
       01 L-BYUSER PIC S9(4) COMP-5.
       01 L-BEFORE PIC S9(9) COMP-5.
       01 L-NAME PIC X(256).
       01 L-NAMELEN PIC S9(9) COMP-5.
       01 L-ROLE PIC X(256).
       01 L-ROLELEN PIC S9(9) COMP-5.
       01 L-RAWSAID PIC X(4096).
       01 L-RAWSAIDLEN PIC S9(9) COMP-5.
       01 L-ISSTDERR PIC S9(4) COMP-5.
       01 L-DURATION PIC S9(18) COMP-5.
       01 L-DURPRESENT PIC S9(4) COMP-5.
       01 L-OUT PIC X(1048576).
       01 L-OUTMAX PIC S9(9) COMP-5.
       01 L-OUTLEN PIC S9(9) COMP-5.
       PROCEDURE DIVISION.
       ENTRY "JOURNAL-ENDING" USING L-DIR L-DIRLEN L-STATE L-WHY
             L-WHYLEN L-BYUSER L-ERR.
           MOVE SPACES TO L-ERR L-STATE L-WHY
           MOVE 0 TO L-WHYLEN L-BYUSER
           MOVE L-DIR(1:L-DIRLEN) TO RS-DIR(1:L-DIRLEN)
           MOVE L-DIRLEN TO RS-DIRLEN
           CALL "JOURNAL-READ" USING RS-DIR RS-DIRLEN RS-ERR
             RS-TAILCODE RS-TAILOFF RS-TAILDETAIL
           IF RS-ERR NOT = SPACES
              MOVE RS-ERR TO L-ERR
              GOBACK
           END-IF
           CALL "JOURNAL-RECORD-COUNT" USING RS-COUNT
           PERFORM RS-DERIVE-ENDING
           MOVE RS-STATE-NAME TO L-STATE
           IF RS-WHYLEN > 0
              MOVE RS-WHY-BUF(1:RS-WHYLEN)
                TO L-WHY(1:RS-WHYLEN)
              MOVE RS-WHYLEN TO L-WHYLEN
           END-IF
           MOVE RS-BYUSER TO L-BYUSER
           GOBACK.

       ENTRY "SUBAGENT-RESULT" USING L-DIR L-DIRLEN L-BEFORE L-NAME
             L-NAMELEN L-ROLE L-ROLELEN L-RAWSAID L-RAWSAIDLEN
             L-ISSTDERR L-DURATION L-DURPRESENT L-OUT L-OUTMAX
             L-OUTLEN L-ERR.
           MOVE SPACES TO L-ERR L-OUT
           MOVE 0 TO L-OUTLEN
           MOVE L-DIR(1:L-DIRLEN) TO RS-DIR(1:L-DIRLEN)
           MOVE L-DIRLEN TO RS-DIRLEN
           MOVE L-BEFORE TO RS-BEFORE
           MOVE L-NAME(1:L-NAMELEN) TO RS-NAME(1:L-NAMELEN)
           MOVE L-NAMELEN TO RS-NAMELEN
           MOVE L-ROLE(1:L-ROLELEN) TO RS-JOB-ROLE(1:L-ROLELEN)
           MOVE L-ROLELEN TO RS-JOB-ROLELEN
           MOVE L-RAWSAID(1:L-RAWSAIDLEN)
             TO RS-SAID-RAW(1:L-RAWSAIDLEN)
           MOVE L-RAWSAIDLEN TO RS-SAID-RAWLEN
           MOVE L-ISSTDERR TO RS-ISSTDERR
           MOVE L-DURATION TO RS-DURATION
           MOVE L-DURPRESENT TO RS-DURPRESENT
           PERFORM RS-NORMALIZE-SAID
           PERFORM RS-INIT-RESULT
           CALL "JOURNAL-READ" USING RS-DIR RS-DIRLEN RS-ERR
             RS-TAILCODE RS-TAILOFF RS-TAILDETAIL
           IF RS-ERR NOT = SPACES
              PERFORM RS-EMIT-NOT-SENT
              PERFORM RS-COPY-RESULT
              GOBACK
           END-IF
           CALL "JOURNAL-RECORD-COUNT" USING RS-COUNT
           IF RS-COUNT <= RS-BEFORE
              PERFORM RS-EMIT-NOT-SENT
              PERFORM RS-COPY-RESULT
              GOBACK
           END-IF
           PERFORM RS-SCAN-THREAD
           PERFORM RS-CHECK-BEGUN
           IF RS-BEGUN = 0
              PERFORM RS-EMIT-NOT-SENT
              PERFORM RS-COPY-RESULT
              GOBACK
           END-IF
           PERFORM RS-COUNT-REQUESTS
           PERFORM RS-COMPUTE-SPEND
           PERFORM RS-FORMAT-COST
           PERFORM RS-COLLECT-SEARCHED
           PERFORM RS-FIND-ANSWER
           PERFORM RS-DERIVE-ENDING
           PERFORM RS-APPLY-RESULT-WHY
           PERFORM RS-BUILD-RESULT
           PERFORM RS-COPY-RESULT
           GOBACK.

       RS-TRAIL-LEN.
           MOVE 0 TO RS-LENBUF-LEN
           PERFORM VARYING RS-I FROM 4096 BY -1 UNTIL RS-I < 1
              IF RS-LENBUF(RS-I:1) NOT = SPACE
                 MOVE RS-I TO RS-LENBUF-LEN
                 EXIT PERFORM
              END-IF
           END-PERFORM
           EXIT.

       RS-APPEND-NUM.
           MOVE RS-FMT-VAL TO RS-FMT-D
           MOVE RS-FMT-D TO RS-FMT-X
           MOVE FUNCTION TRIM(RS-FMT-X) TO RS-FMT-X2
           MOVE 0 TO RS-APPEND-LEN
           PERFORM VARYING RS-I FROM 1 BY 1 UNTIL RS-I > 18
              IF RS-FMT-X2(RS-I:1) = SPACE
                 EXIT PERFORM
              END-IF
              ADD 1 TO RS-APPEND-LEN
           END-PERFORM
           IF RS-APPEND-LEN > 0
              STRING RS-FMT-X2(1:RS-APPEND-LEN) DELIMITED BY SIZE
                INTO RS-RESULT(RS-RESLEN + 1:RS-APPEND-LEN)
              END-STRING
              ADD RS-APPEND-LEN TO RS-RESLEN
           END-IF
           EXIT.

       RS-COPY-RESULT.
           IF RS-RESLEN > L-OUTMAX
              MOVE "string_too_long" TO L-ERR
              MOVE 0 TO L-OUTLEN
           ELSE
              MOVE RS-RESULT(1:RS-RESLEN) TO L-OUT(1:RS-RESLEN)
              MOVE RS-RESLEN TO L-OUTLEN
           END-IF
           EXIT.

       RS-INIT-RESULT.
           MOVE 0 TO RS-NS-CNT RS-RID-CNT RS-OPEN-CNT
           COMPUTE RS-START = RS-BEFORE + 1
           MOVE 0 TO RS-ACTIVE-ASK RS-ASKED RS-OVER RS-NOTED
           MOVE 0 TO RS-LAST-STATE RS-LAST-BYUSER
           MOVE SPACES TO RS-LAST-WHY
           MOVE 0 TO RS-LAST-WHYLEN
           MOVE SPACES TO RS-ROLE
           MOVE 0 TO RS-ROLELEN
           MOVE L-ROLE(1:L-ROLELEN) TO RS-ROLE(1:L-ROLELEN)
           MOVE L-ROLELEN TO RS-ROLELEN
           MOVE SPACES TO RS-MODEL
           MOVE 0 TO RS-MODELLEN
           MOVE SPACES TO RS-EFFORT
           MOVE 0 TO RS-EFFORTLEN
           MOVE 0 TO RS-EFFORT-PRESENT
           MOVE SPACES TO RS-BILLING
           MOVE 0 TO RS-BILLINGLEN
           MOVE 0 TO RS-OUTSIDE RS-REQUESTS RS-SEARCHES RS-UNKNOWN
           MOVE 0 TO RS-SETTLED
           MOVE SPACES TO RS-COST
           MOVE 0 TO RS-COSTLEN
           MOVE 0 TO RS-HAS-ANSWER RS-ANSWERLEN RS-OMITTED-PRESENT
           MOVE 0 TO RS-SEARCHED-COUNT RS-SEARCHED-LEN
           MOVE SPACES TO RS-SEARCHED-JSON
           MOVE 0 TO RS-SOURCES-COUNT RS-SOURCES-LEN
           MOVE SPACES TO RS-SOURCES-JSON
           MOVE 0 TO RS-TERMS-FOUND
           MOVE 0 TO RS-BEGUN
           MOVE 0 TO RS-RESLEN
           MOVE SPACES TO RS-RESULT
           EXIT.

       RS-NORMALIZE-SAID.
           IF RS-ISSTDERR = 0
              MOVE RS-SAID-RAW(1:RS-SAID-RAWLEN) TO RS-SAID
              MOVE RS-SAID-RAWLEN TO RS-SAIDLEN
              EXIT PARAGRAPH
           END-IF
           IF RS-SAID-RAWLEN = 0
              MOVE "subagent exited without output" TO RS-SAID
              MOVE 30 TO RS-SAIDLEN
              EXIT PARAGRAPH
           END-IF
           MOVE RS-SAID-RAWLEN TO RS-TMP-LINELEN
           IF RS-SAID-RAW(RS-TMP-LINELEN:1) = X"0A"
              SUBTRACT 1 FROM RS-TMP-LINELEN
              IF RS-TMP-LINELEN > 0 AND
                 RS-SAID-RAW(RS-TMP-LINELEN:1) = X"0D"
                 SUBTRACT 1 FROM RS-TMP-LINELEN
              END-IF
           END-IF
           MOVE RS-TMP-LINELEN TO RS-LINE-START
           PERFORM UNTIL RS-LINE-START <= 1 OR
              RS-SAID-RAW(RS-LINE-START:1) = X"0A"
              SUBTRACT 1 FROM RS-LINE-START
           END-PERFORM
           IF RS-SAID-RAW(RS-LINE-START:1) = X"0A"
              ADD 1 TO RS-LINE-START
           END-IF
           COMPUTE RS-TMP-LINELEN =
              RS-TMP-LINELEN - RS-LINE-START + 1
           IF RS-TMP-LINELEN < 0
              MOVE 0 TO RS-TMP-LINELEN
           END-IF
           MOVE SPACES TO RS-TMP-LINE
           IF RS-TMP-LINELEN > 0
              MOVE RS-SAID-RAW(RS-LINE-START:RS-TMP-LINELEN)
                TO RS-TMP-LINE(1:RS-TMP-LINELEN)
           END-IF
           MOVE SPACES TO RS-SAID
           MOVE RS-TMP-LINELEN TO RS-SAIDLEN
           IF RS-TMP-LINELEN > 0
              MOVE RS-TMP-LINE(1:RS-TMP-LINELEN)
                TO RS-SAID(1:RS-TMP-LINELEN)
           END-IF
           IF RS-TMP-LINELEN = 0
              EXIT PARAGRAPH
           END-IF
           MOVE RS-TMP-LINE TO RS-PAYLOAD(1:RS-TMP-LINELEN)
           CALL "JSON-PARSE" USING RS-PAYLOAD RS-TMP-LINELEN RS-NODE
             RS-JERR RS-JERRPOS
           IF RS-NODE = 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING RS-NODE RS-TYPE
           IF RS-TYPE NOT = 1
              EXIT PARAGRAPH
           END-IF
           MOVE "error" TO RS-KEY
           MOVE 5 TO RS-KEYLEN
           PERFORM RS-LOOKUP-KEY
           IF RS-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING RS-CHILD RS-TYPE
           IF RS-TYPE NOT = 3
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-GET-STRING" USING RS-CHILD RS-STR RS-STRMAX
             RS-STRLEN RS-JERR
           IF FUNCTION TRIM(RS-JERR) NOT = SPACES
              EXIT PARAGRAPH
           END-IF
           IF RS-STRLEN > 4096
              MOVE RS-STR(1:4096) TO RS-SAID
              MOVE 4096 TO RS-SAIDLEN
           ELSE
              MOVE SPACES TO RS-SAID
              MOVE RS-STR(1:RS-STRLEN) TO RS-SAID(1:RS-STRLEN)
              MOVE RS-STRLEN TO RS-SAIDLEN
           END-IF
           EXIT.

       RS-LOAD-RECORD.
           CALL "JOURNAL-RECORD-KIND" USING RS-IDX RS-KIND
           CALL "JOURNAL-RECORD-PAYLOAD" USING RS-IDX RS-PAYLOAD
             RS-PAYLOADMAX RS-PAYLOADLEN RS-ERR
           IF RS-ERR NOT = SPACES
              MOVE 0 TO RS-NODE
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-PARSE" USING RS-PAYLOAD RS-PAYLOADLEN RS-NODE
             RS-JERR RS-JERRPOS
           IF RS-NODE = 0
              EXIT PARAGRAPH
           END-IF
           MOVE RS-NODE TO RS-ROOT
           EXIT.

       RS-LOOKUP-KEY.
           CALL "JSON-FIND" USING RS-NODE RS-KEY RS-KEYLEN RS-CHILD
           EXIT.

       RS-GET-STR-KEY.
           MOVE SPACES TO RS-STR
           MOVE 0 TO RS-STRLEN
           MOVE SPACES TO RS-JERR
           PERFORM RS-LOOKUP-KEY
           IF RS-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-GET-STRING" USING RS-CHILD RS-STR RS-STRMAX
             RS-STRLEN RS-JERR
           EXIT.

       RS-GET-INT-KEY.
           MOVE 0 TO RS-VAL
           MOVE 0 TO RS-OK
           PERFORM RS-LOOKUP-KEY
           IF RS-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-GET-INT" USING RS-CHILD RS-VAL RS-OK
           EXIT.

       RS-GET-BOOL-KEY.
           MOVE 0 TO RS-OK
           PERFORM RS-LOOKUP-KEY
           IF RS-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-GET-BOOL" USING RS-CHILD RS-VAL RS-OK
           EXIT.

       RS-PLAIN-ERROR.
           MOVE SPACES TO RS-ERR-OUT
           MOVE 0 TO RS-ERR-OUTLEN
           IF RS-ERR-INLEN <= 0
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO RS-K
           PERFORM VARYING RS-I FROM 1 BY 1 UNTIL RS-I > RS-ERR-INLEN
              IF RS-ERR-IN(RS-I:1) = ":" AND RS-I < RS-ERR-INLEN AND
                 RS-ERR-IN(RS-I + 1:1) = " "
                 MOVE RS-I TO RS-K
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF RS-K > 0
              MOVE 1 TO RS-CODE-OK
              MOVE 0 TO RS-I
              PERFORM VARYING RS-J FROM 1 BY 1 UNTIL RS-J >= RS-K
                 MOVE RS-ERR-IN(RS-J:1) TO RS-CH
                 IF RS-CH = "_"
                    MOVE 1 TO RS-I
                 ELSE
                    MOVE FUNCTION ORD(RS-CH) TO RS-ORD
                    SUBTRACT 1 FROM RS-ORD
                    IF RS-ORD < 97 OR RS-ORD > 122
                       MOVE 0 TO RS-CODE-OK
                    END-IF
                 END-IF
              END-PERFORM
              IF RS-I = 0
                 MOVE 0 TO RS-CODE-OK
              END-IF
              IF RS-CODE-OK = 1
                 COMPUTE RS-J = RS-K + 2
                 COMPUTE RS-ERR-OUTLEN = RS-ERR-INLEN - RS-J + 1
                 IF RS-ERR-OUTLEN > 0
                    MOVE RS-ERR-IN(RS-J:RS-ERR-OUTLEN)
                      TO RS-ERR-OUT(1:RS-ERR-OUTLEN)
                 ELSE
                    MOVE 0 TO RS-ERR-OUTLEN
                 END-IF
                 EXIT PARAGRAPH
              END-IF
           END-IF
           MOVE RS-ERR-IN(1:RS-ERR-INLEN)
             TO RS-ERR-OUT(1:RS-ERR-INLEN)
           MOVE RS-ERR-INLEN TO RS-ERR-OUTLEN
           EXIT.

       RS-STOPPED-BY-USER.
           MOVE 0 TO RS-STOPPED-FLAG
           IF RS-ERR-INLEN >= 16 AND
              RS-ERR-IN(1:16) = "stopped_by_owner"
              MOVE 1 TO RS-STOPPED-FLAG
              EXIT PARAGRAPH
           END-IF
           IF RS-ERR-INLEN >= 14 AND
              RS-ERR-IN(1:14) = "you stopped it"
              MOVE 1 TO RS-STOPPED-FLAG
           END-IF
           EXIT.

       RS-CHECK-BEGUN.
           MOVE 0 TO RS-BEGUN
           PERFORM VARYING RS-IDX FROM RS-START BY 1
              UNTIL RS-IDX > RS-COUNT
              PERFORM RS-LOAD-RECORD
              IF RS-NODE = 0
                 EXIT PERFORM
              END-IF
              IF RS-KIND = 3
                 MOVE "by" TO RS-KEY MOVE 2 TO RS-KEYLEN
                 PERFORM RS-GET-STR-KEY
                 IF RS-STRLEN = 4 AND RS-STR(1:4) = "lead"
                    MOVE 1 TO RS-BEGUN
                    EXIT PERFORM
                 END-IF
              END-IF
           END-PERFORM
           EXIT.

       RS-SCAN-THREAD.
           MOVE 0 TO RS-NS-CNT RS-RID-CNT
           PERFORM VARYING RS-IDX FROM 1 BY 1 UNTIL RS-IDX > RS-COUNT
              PERFORM RS-LOAD-RECORD
              IF RS-NODE = 0
                 EXIT PERFORM
              END-IF
              EVALUATE RS-KIND
                 WHEN 1
                    MOVE "role" TO RS-KEY MOVE 4 TO RS-KEYLEN
                    PERFORM RS-GET-STR-KEY
                    IF RS-CHILD > 0 AND RS-JERR = SPACES
                       MOVE RS-STR(1:RS-STRLEN) TO RS-ROLE
                       MOVE RS-STRLEN TO RS-ROLELEN
                    END-IF
                 WHEN 2
                    PERFORM RS-SCAN-TERMS
                 WHEN 5
                    MOVE "id" TO RS-KEY MOVE 2 TO RS-KEYLEN
                    PERFORM RS-GET-STR-KEY
                    IF RS-STRLEN <= 256
                       ADD 1 TO RS-RID-CNT
                       IF RS-RID-CNT <= 8192
                          MOVE RS-STRLEN TO RS-RID-LEN(RS-RID-CNT)
                          MOVE RS-STR(1:RS-STRLEN)
                            TO RS-RID-ID(RS-RID-CNT)
                       END-IF
                    END-IF
                    IF RS-IDX > RS-BEFORE
                       MOVE "outcome" TO RS-KEY MOVE 7 TO RS-KEYLEN
                       PERFORM RS-LOOKUP-KEY
                       IF RS-CHILD > 0
                          MOVE RS-CHILD TO RS-SAVE1
                          MOVE RS-CHILD TO RS-NODE
                          MOVE "outcome" TO RS-KEY MOVE 7 TO RS-KEYLEN
                          PERFORM RS-GET-STR-KEY
                          IF RS-STRLEN = 5 AND
                             RS-STR(1:5) = "model"
                             MOVE "status" TO RS-KEY
                             MOVE 6 TO RS-KEYLEN
                             PERFORM RS-GET-STR-KEY
                             IF RS-STRLEN = 8 AND
                                RS-STR(1:8) = "not_sent"
                                ADD 1 TO RS-NS-CNT
                                IF RS-NS-CNT <= 8192
                                   MOVE RS-ROOT TO RS-NODE
                                   MOVE "id" TO RS-KEY
                                   MOVE 2 TO RS-KEYLEN
                                   PERFORM RS-GET-STR-KEY
                                   IF RS-STRLEN <= 256
                                      MOVE RS-STRLEN
                                        TO RS-NS-LEN(RS-NS-CNT)
                                      MOVE RS-STR(1:RS-STRLEN)
                                        TO RS-NS-ID(RS-NS-CNT)
                                   END-IF
                                END-IF
                             END-IF
                          END-IF
                       END-IF
                    END-IF
              END-EVALUATE
           END-PERFORM
           EXIT.

       RS-SCAN-TERMS.
           MOVE 1 TO RS-TERMS-FOUND
           MOVE "route" TO RS-KEY MOVE 5 TO RS-KEYLEN
           PERFORM RS-LOOKUP-KEY
           IF RS-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           MOVE RS-CHILD TO RS-SAVE1
           MOVE RS-CHILD TO RS-NODE
           MOVE "model" TO RS-KEY MOVE 5 TO RS-KEYLEN
           PERFORM RS-GET-STR-KEY
           IF RS-CHILD > 0
              MOVE RS-STR(1:RS-STRLEN) TO RS-MODEL
              MOVE RS-STRLEN TO RS-MODELLEN
           END-IF
           MOVE "effort" TO RS-KEY MOVE 6 TO RS-KEYLEN
           PERFORM RS-GET-STR-KEY
           IF RS-CHILD > 0 AND RS-JERR = SPACES
              MOVE RS-STR(1:RS-STRLEN) TO RS-EFFORT
              MOVE RS-STRLEN TO RS-EFFORTLEN
              MOVE 1 TO RS-EFFORT-PRESENT
           ELSE
              MOVE 0 TO RS-EFFORT-PRESENT
           END-IF
           MOVE "billing" TO RS-KEY MOVE 7 TO RS-KEYLEN
           PERFORM RS-GET-STR-KEY
           IF RS-CHILD > 0
              MOVE RS-STR(1:RS-STRLEN) TO RS-BILLING
              MOVE RS-STRLEN TO RS-BILLINGLEN
           END-IF
           MOVE RS-SAVE1 TO RS-NODE
           MOVE RS-ROOT TO RS-NODE
           MOVE "web" TO RS-KEY MOVE 3 TO RS-KEYLEN
           PERFORM RS-GET-BOOL-KEY
           IF RS-OK = 1 AND RS-VAL = 1
              MOVE 1 TO RS-OUTSIDE
           END-IF
           MOVE "search" TO RS-KEY MOVE 6 TO RS-KEYLEN
           PERFORM RS-LOOKUP-KEY
           IF RS-CHILD > 0
              CALL "JSON-TYPE" USING RS-CHILD RS-TYPE
              IF RS-TYPE = 1
                 MOVE 1 TO RS-OUTSIDE
              END-IF
           END-IF
           EXIT.

       RS-COUNT-REQUESTS.
           MOVE 0 TO RS-REQUESTS
           MOVE 0 TO RS-ASKED-MODELS
           PERFORM VARYING RS-IDX FROM RS-START BY 1
              UNTIL RS-IDX > RS-COUNT
              PERFORM RS-LOAD-RECORD
              IF RS-NODE = 0
                 EXIT PERFORM
              END-IF
              IF RS-KIND = 4
                 MOVE "id" TO RS-KEY MOVE 2 TO RS-KEYLEN
                 PERFORM RS-GET-STR-KEY
                 MOVE RS-STR(1:RS-STRLEN) TO RS-ID-STR
                 MOVE RS-STRLEN TO RS-ID-LEN
                 MOVE "effect" TO RS-KEY MOVE 6 TO RS-KEYLEN
                 PERFORM RS-LOOKUP-KEY
                 IF RS-CHILD > 0
                    MOVE RS-CHILD TO RS-SAVE1
                    MOVE RS-CHILD TO RS-NODE
                    MOVE "effect" TO RS-KEY MOVE 6 TO RS-KEYLEN
                    PERFORM RS-GET-STR-KEY
                    IF RS-STRLEN = 5 AND RS-STR(1:5) = "model"
                       ADD 1 TO RS-ASKED-MODELS
                       PERFORM RS-IS-NOT-SENT
                       IF RS-ID-FOUND = 0
                          ADD 1 TO RS-REQUESTS
                       END-IF
                    END-IF
                    MOVE RS-ROOT TO RS-NODE
                 END-IF
              END-IF
           END-PERFORM
           EXIT.

       RS-IS-NOT-SENT.
           MOVE 0 TO RS-ID-FOUND
           PERFORM VARYING RS-I FROM 1 BY 1 UNTIL RS-I > RS-NS-CNT
              IF RS-NS-LEN(RS-I) = RS-ID-LEN AND
                 RS-NS-ID(RS-I)(1:RS-ID-LEN) =
                 RS-ID-STR(1:RS-ID-LEN)
                 MOVE 1 TO RS-ID-FOUND
                 EXIT PERFORM
              END-IF
           END-PERFORM
           EXIT.

       RS-IS-RECEIPT-ID.
           MOVE 0 TO RS-ID-FOUND
           PERFORM VARYING RS-I FROM 1 BY 1 UNTIL RS-I > RS-RID-CNT
              IF RS-RID-LEN(RS-I) = RS-ID-LEN AND
                 RS-RID-ID(RS-I)(1:RS-ID-LEN) =
                 RS-ID-STR(1:RS-ID-LEN)
                 MOVE 1 TO RS-ID-FOUND
                 EXIT PERFORM
              END-IF
           END-PERFORM
           EXIT.

       RS-COMPUTE-SPEND.
           MOVE 0 TO RS-UNKNOWN RS-SEARCHES
           MOVE 0 TO RS-SETTLED
           PERFORM VARYING RS-IDX FROM RS-START BY 1
              UNTIL RS-IDX > RS-COUNT
              PERFORM RS-LOAD-RECORD
              IF RS-NODE = 0
                 EXIT PERFORM
              END-IF
              EVALUATE RS-KIND
                 WHEN 5
                    PERFORM RS-SPEND-RECEIPT
                 WHEN 4
                    PERFORM RS-SPEND-INTENT
              END-EVALUATE
           END-PERFORM
           EXIT.

       RS-SPEND-RECEIPT.
           MOVE "outcome" TO RS-KEY MOVE 7 TO RS-KEYLEN
           PERFORM RS-LOOKUP-KEY
           IF RS-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           MOVE RS-CHILD TO RS-SAVE1
           MOVE RS-CHILD TO RS-NODE
           MOVE "outcome" TO RS-KEY MOVE 7 TO RS-KEYLEN
           PERFORM RS-GET-STR-KEY
           IF RS-STRLEN NOT = 5 OR RS-STR(1:5) NOT = "model"
              EXIT PARAGRAPH
           END-IF
           MOVE "status" TO RS-KEY MOVE 6 TO RS-KEYLEN
           PERFORM RS-GET-STR-KEY
           MOVE RS-STR(1:RS-STRLEN) TO RS-STATUS
           MOVE RS-STRLEN TO RS-STATUSLEN
           IF RS-STATUSLEN = 8 AND RS-STATUS(1:8) = "not_sent"
              EXIT PARAGRAPH
           END-IF
           MOVE "billing" TO RS-KEY MOVE 7 TO RS-KEYLEN
           PERFORM RS-LOOKUP-KEY
           IF RS-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           MOVE RS-CHILD TO RS-CHILD2
           MOVE RS-CHILD TO RS-NODE
           MOVE "status" TO RS-KEY MOVE 6 TO RS-KEYLEN
           PERFORM RS-GET-STR-KEY
           MOVE RS-STR(1:RS-STRLEN) TO RS-BILL-STATUS
           MOVE RS-STRLEN TO RS-BILL-STATUSLEN
           EVALUATE TRUE
              WHEN RS-BILL-STATUSLEN = 7 AND
                   RS-BILL-STATUS(1:7) = "settled"
                 MOVE "cost_picos" TO RS-KEY MOVE 10 TO RS-KEYLEN
                 PERFORM RS-GET-COST
                 ADD RS-PICOS TO RS-SETTLED
              WHEN RS-BILL-STATUSLEN = 7 AND
                   RS-BILL-STATUS(1:7) = "unknown"
                 ADD 1 TO RS-UNKNOWN
           END-EVALUATE
           MOVE RS-CHILD2 TO RS-NODE
           EXIT.

       RS-SPEND-INTENT.
           MOVE "effect" TO RS-KEY MOVE 6 TO RS-KEYLEN
           PERFORM RS-LOOKUP-KEY
           IF RS-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           MOVE RS-CHILD TO RS-SAVE1
           MOVE RS-CHILD TO RS-NODE
           MOVE "effect" TO RS-KEY MOVE 6 TO RS-KEYLEN
           PERFORM RS-GET-STR-KEY
           IF RS-STRLEN = 6 AND RS-STR(1:6) = "search"
              MOVE RS-ROOT TO RS-NODE
              MOVE "id" TO RS-KEY MOVE 2 TO RS-KEYLEN
              PERFORM RS-GET-STR-KEY
              MOVE RS-STR(1:RS-STRLEN) TO RS-ID-STR
              MOVE RS-STRLEN TO RS-ID-LEN
              ADD 1 TO RS-SEARCHES
              EXIT PARAGRAPH
           END-IF
           IF RS-STRLEN = 5 AND RS-STR(1:5) = "model"
              MOVE "api" TO RS-KEY MOVE 3 TO RS-KEYLEN
              PERFORM RS-GET-STR-KEY
              MOVE SPACES TO RS-OPEN-MODEL-API
              IF RS-CHILD > 0
                 MOVE RS-STR(1:RS-STRLEN) TO RS-OPEN-MODEL-API
                 MOVE RS-STRLEN TO RS-OPEN-MODEL-APILEN
              ELSE
                 MOVE "chat" TO RS-OPEN-MODEL-API
                 MOVE 4 TO RS-OPEN-MODEL-APILEN
              END-IF
              IF RS-OPEN-MODEL-APILEN = 4 AND
                 RS-OPEN-MODEL-API(1:4) = "chat"
                 MOVE RS-ROOT TO RS-NODE
                 MOVE "id" TO RS-KEY MOVE 2 TO RS-KEYLEN
                 PERFORM RS-GET-STR-KEY
                 MOVE RS-STR(1:RS-STRLEN) TO RS-ID-STR
                 MOVE RS-STRLEN TO RS-ID-LEN
                 PERFORM RS-IS-RECEIPT-ID
                 IF RS-ID-FOUND = 0
                    ADD 1 TO RS-UNKNOWN
                 END-IF
              END-IF
           END-IF
           EXIT.

       RS-GET-COST.
           MOVE 0 TO RS-PICOS
           MOVE 0 TO RS-PICOS-WHOLE
           PERFORM RS-LOOKUP-KEY
           IF RS-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING RS-CHILD RS-TYPE
           IF RS-TYPE = 4
              CALL "JSON-GET-INT" USING RS-CHILD RS-VAL RS-OK
              IF RS-OK = 1 AND RS-VAL >= 0
                 MOVE RS-VAL TO RS-PICOS
              END-IF
              EXIT PARAGRAPH
           END-IF
           IF RS-TYPE = 3
              CALL "JSON-GET-STRING" USING RS-CHILD RS-STR RS-STRMAX
                RS-STRLEN RS-JERR
              IF FUNCTION TRIM(RS-JERR) = SPACES
                 PERFORM RS-PARSE-PICOS-STR
              END-IF
           END-IF
           EXIT.

       RS-PARSE-PICOS-STR.
           MOVE 0 TO RS-PICOS
           PERFORM VARYING RS-I FROM 1 BY 1 UNTIL RS-I > RS-STRLEN
              MOVE RS-STR(RS-I:1) TO RS-CH
              MOVE FUNCTION ORD(RS-CH) TO RS-ORD
              SUBTRACT 1 FROM RS-ORD
              IF RS-ORD < 48 OR RS-ORD > 57
                 EXIT PARAGRAPH
              END-IF
              COMPUTE RS-PICOS =
                 RS-PICOS * 10 + RS-ORD - 48
           END-PERFORM
           EXIT.

       RS-FORMAT-COST.
           MOVE SPACES TO RS-COST
           MOVE 0 TO RS-COSTLEN RS-NEED-COMMA
           MOVE 0 TO RS-COST-SETTLED-NONZERO
           IF RS-SETTLED NOT = 0
              MOVE 1 TO RS-COST-SETTLED-NONZERO
              PERFORM RS-FORMAT-PICOS
              PERFORM RS-COST-APPEND-STR
              MOVE 1 TO RS-NEED-COMMA
           END-IF
           IF RS-UNKNOWN > 0
              IF RS-ASKED-MODELS = RS-UNKNOWN
                 MOVE "unknown cost" TO RS-STR
                 MOVE 12 TO RS-STRLEN
              ELSE
                 MOVE RS-UNKNOWN TO RS-FMT-VAL
                 PERFORM RS-FMT
                 MOVE SPACES TO RS-STR
                 STRING FUNCTION TRIM(RS-FMT-X)
                   " at unknown cost" DELIMITED BY SIZE INTO RS-STR
                 END-STRING
                 MOVE RS-STR TO RS-LENBUF
                 PERFORM RS-TRAIL-LEN
                 MOVE RS-LENBUF-LEN TO RS-STRLEN
              END-IF
              PERFORM RS-COST-APPEND-STR
              MOVE 1 TO RS-NEED-COMMA
           END-IF
           IF RS-COSTLEN = 0
              MOVE 0 TO RS-PLAN
              IF RS-BILLINGLEN = 12 AND
                 RS-BILLING(1:12) = "subscription"
                 MOVE 1 TO RS-PLAN
              END-IF
              IF RS-PLAN = 1
                 MOVE "on a plan" TO RS-STR
                 MOVE 9 TO RS-STRLEN
              ELSE
                 MOVE "$0" TO RS-STR
                 MOVE 2 TO RS-STRLEN
              END-IF
              PERFORM RS-COST-APPEND-STR
              MOVE 1 TO RS-NEED-COMMA
           END-IF
           IF RS-SEARCHES > 0
              MOVE RS-SEARCHES TO RS-FMT-VAL
              PERFORM RS-FMT
              MOVE FUNCTION TRIM(RS-FMT-X) TO RS-FMT-X2
              MOVE 0 TO RS-APPEND-LEN
              PERFORM VARYING RS-I FROM 1 BY 1 UNTIL RS-I > 18
                 IF RS-FMT-X2(RS-I:1) = SPACE
                    EXIT PERFORM
                 END-IF
                 ADD 1 TO RS-APPEND-LEN
              END-PERFORM
              MOVE SPACES TO RS-STR
              IF RS-SEARCHES = 1
                 STRING RS-FMT-X2(1:RS-APPEND-LEN) " search"
                   DELIMITED BY SIZE INTO RS-STR
                 END-STRING
                 COMPUTE RS-STRLEN = RS-APPEND-LEN + 7
              ELSE
                 STRING RS-FMT-X2(1:RS-APPEND-LEN) " searches"
                   DELIMITED BY SIZE INTO RS-STR
                 END-STRING
                 COMPUTE RS-STRLEN = RS-APPEND-LEN + 9
              END-IF
              PERFORM RS-COST-APPEND-STR
           END-IF
           EXIT.

       RS-CALC-TRIM-LEN.
           MOVE 0 TO RS-STRLEN
           PERFORM VARYING RS-I FROM 1 BY 1 UNTIL RS-I > 256
              IF RS-STR(RS-I:1) = SPACE
                 EXIT PERFORM
              END-IF
              ADD 1 TO RS-STRLEN
           END-PERFORM
           EXIT.

       RS-COST-APPEND-STR.
           IF RS-NEED-COMMA = 1 AND RS-COSTLEN > 0
              STRING " and " DELIMITED BY SIZE
                INTO RS-COST(RS-COSTLEN + 1:5)
              END-STRING
              ADD 5 TO RS-COSTLEN
           END-IF
           IF RS-STRLEN > 0
              STRING RS-STR(1:RS-STRLEN) DELIMITED BY SIZE
                INTO RS-COST(RS-COSTLEN + 1:RS-STRLEN)
              END-STRING
              ADD RS-STRLEN TO RS-COSTLEN
           END-IF
           EXIT.

       RS-FORMAT-PICOS.
           DIVIDE RS-SETTLED BY 1000000000000
             GIVING RS-PICOS-WHOLE REMAINDER RS-PICOS-FRAC
           MOVE RS-PICOS-WHOLE TO RS-FMT-VAL
           PERFORM RS-FMT
           MOVE FUNCTION TRIM(RS-FMT-X) TO RS-WHOLE-STR
           MOVE 0 TO RS-STRLEN
           PERFORM VARYING RS-I FROM 1 BY 1 UNTIL RS-I > 18
              IF RS-WHOLE-STR(RS-I:1) = SPACE
                 EXIT PERFORM
              END-IF
              ADD 1 TO RS-STRLEN
           END-PERFORM
           MOVE SPACES TO RS-STR
           STRING "$" RS-WHOLE-STR(1:RS-STRLEN) "."
             DELIMITED BY SIZE INTO RS-STR
           END-STRING
           IF RS-PICOS-FRAC = 0
              STRING FUNCTION TRIM(RS-STR) "00"
                DELIMITED BY SIZE INTO RS-STR
              END-STRING
              PERFORM RS-CALC-TRIM-LEN
              EXIT PARAGRAPH
           END-IF
           MOVE RS-PICOS-FRAC TO RS-FMT-VAL
           MOVE 12 TO RS-K
           MOVE SPACES TO RS-FRAC-STR
           PERFORM VARYING RS-I FROM 12 BY -1 UNTIL RS-I < 1
              COMPUTE RS-J = FUNCTION MOD(RS-FMT-VAL, 10)
              COMPUTE RS-FMT-VAL = RS-FMT-VAL / 10
              MOVE FUNCTION CHAR(RS-J + 49) TO RS-FRAC-STR(RS-I:1)
           END-PERFORM
           PERFORM UNTIL RS-K < 2 OR RS-FRAC-STR(RS-K:1) NOT = "0"
              SUBTRACT 1 FROM RS-K
           END-PERFORM
           IF RS-K < 2
              MOVE 2 TO RS-K
              MOVE "0" TO RS-FRAC-STR(2:1)
           END-IF
           MOVE SPACES TO RS-STR
           STRING "$" RS-WHOLE-STR(1:RS-STRLEN) "."
             RS-FRAC-STR(1:RS-K)
             DELIMITED BY SIZE INTO RS-STR
           END-STRING
           PERFORM RS-CALC-TRIM-LEN
           EXIT.

       RS-FMT.
           MOVE RS-FMT-VAL TO RS-FMT-D
           MOVE RS-FMT-D TO RS-FMT-X
           EXIT.

       RS-COLLECT-SEARCHED.
           MOVE 0 TO RS-SEARCHED-COUNT
           MOVE 0 TO RS-SEARCHED-LEN
           MOVE SPACES TO RS-SEARCHED-JSON
           PERFORM VARYING RS-IDX FROM RS-START BY 1
              UNTIL RS-IDX > RS-COUNT
              PERFORM RS-LOAD-RECORD
              IF RS-NODE = 0
                 EXIT PERFORM
              END-IF
              IF RS-KIND = 9
                 PERFORM RS-SEARCH-ENTRY
              END-IF
              IF RS-KIND = 5
                 MOVE "outcome" TO RS-KEY MOVE 7 TO RS-KEYLEN
                 PERFORM RS-LOOKUP-KEY
                 IF RS-CHILD > 0
                    MOVE RS-CHILD TO RS-SAVE1
                    MOVE RS-CHILD TO RS-NODE
                    MOVE "outcome" TO RS-KEY MOVE 7 TO RS-KEYLEN
                    PERFORM RS-GET-STR-KEY
                    IF RS-STRLEN = 6 AND RS-STR(1:6) = "search"
                       MOVE "error" TO RS-KEY MOVE 5 TO RS-KEYLEN
                       PERFORM RS-GET-STR-KEY
                       IF RS-CHILD > 0 AND RS-JERR = SPACES
                          PERFORM RS-ADD-SEARCHED-FAILED
                       END-IF
                    END-IF
                 END-IF
              END-IF
           END-PERFORM
           EXIT.

       RS-SEARCH-ENTRY.
           MOVE "queries" TO RS-KEY MOVE 7 TO RS-KEYLEN
           PERFORM RS-LOOKUP-KEY
           IF RS-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           MOVE RS-CHILD TO RS-SAVE1
           CALL "JSON-ARRAY-COUNT" USING RS-SAVE1 RS-ARRAY-CNT
           MOVE SPACES TO RS-QUERY-JOINED
           MOVE 0 TO RS-QUERY-JOINEDLEN
           MOVE 1 TO RS-QUERY-FIRST
           PERFORM VARYING RS-ARRAY-IDX FROM 1 BY 1
              UNTIL RS-ARRAY-IDX > RS-ARRAY-CNT
              CALL "JSON-ARRAY-AT" USING RS-SAVE1 RS-ARRAY-IDX
                RS-ARRAY-NODE
              CALL "JSON-GET-STRING" USING RS-ARRAY-NODE RS-STR
                RS-STRMAX RS-STRLEN RS-JERR
              PERFORM RS-RUST-DEBUG
              IF RS-QUERY-FIRST = 0
                 STRING ", " DELIMITED BY SIZE
                   INTO RS-QUERY-JOINED(RS-QUERY-JOINEDLEN + 1:2)
                 END-STRING
                 ADD 2 TO RS-QUERY-JOINEDLEN
              END-IF
              MOVE 0 TO RS-QUERY-FIRST
              IF RS-DEBUG-LEN > 0
                 STRING RS-DEBUG-OUT(1:RS-DEBUG-LEN)
                   DELIMITED BY SIZE
                   INTO RS-QUERY-JOINED(RS-QUERY-JOINEDLEN + 1:
                        RS-DEBUG-LEN)
                 END-STRING
                 ADD RS-DEBUG-LEN TO RS-QUERY-JOINEDLEN
              END-IF
           END-PERFORM
           MOVE RS-SAVE1 TO RS-NODE
           MOVE RS-ROOT TO RS-NODE
           MOVE "pages" TO RS-KEY MOVE 5 TO RS-KEYLEN
           PERFORM RS-GET-INT-KEY
           MOVE RS-VAL TO RS-SEARCH-PAGES
           MOVE "shared" TO RS-KEY MOVE 6 TO RS-KEYLEN
           PERFORM RS-GET-BOOL-KEY
           MOVE 0 TO RS-SEARCH-SHARED
           IF RS-OK = 1 AND RS-VAL = 1
              MOVE 1 TO RS-SEARCH-SHARED
           END-IF
           MOVE "by" TO RS-KEY MOVE 2 TO RS-KEYLEN
           PERFORM RS-GET-STR-KEY
           MOVE RS-STR(1:RS-STRLEN) TO RS-SEARCH-BY
           MOVE RS-STRLEN TO RS-SEARCH-BYLEN
           MOVE SPACES TO RS-STR
           MOVE 0 TO RS-STRLEN
           IF RS-QUERY-JOINEDLEN > 0
              MOVE RS-QUERY-JOINED(1:RS-QUERY-JOINEDLEN)
                TO RS-STR(1:RS-QUERY-JOINEDLEN)
              MOVE RS-QUERY-JOINEDLEN TO RS-STRLEN
           END-IF
           STRING ": " DELIMITED BY SIZE
             INTO RS-STR(RS-STRLEN + 1:2)
           END-STRING
           ADD 2 TO RS-STRLEN
           MOVE RS-SEARCH-PAGES TO RS-FMT-VAL
           PERFORM RS-FMT
           STRING FUNCTION TRIM(RS-FMT-X) " page"
             DELIMITED BY SIZE INTO RS-STR(RS-STRLEN + 1:32)
           END-STRING
           PERFORM RS-CALC-TRIM-LEN
           IF RS-SEARCH-PAGES NOT = 1
              STRING "s" DELIMITED BY SIZE
                INTO RS-STR(RS-STRLEN + 1:1)
              END-STRING
              ADD 1 TO RS-STRLEN
           END-IF
           STRING ", " DELIMITED BY SIZE
             INTO RS-STR(RS-STRLEN + 1:2)
           END-STRING
           ADD 2 TO RS-STRLEN
           IF RS-SEARCH-SHARED = 1
              STRING "asked before in this turn" DELIMITED BY SIZE
                INTO RS-STR(RS-STRLEN + 1:24)
              END-STRING
              ADD 24 TO RS-STRLEN
           ELSE
              STRING "by " RS-SEARCH-BY(1:RS-SEARCH-BYLEN)
                DELIMITED BY SIZE INTO RS-STR(RS-STRLEN + 1:258)
              END-STRING
              COMPUTE RS-STRLEN = RS-STRLEN + 3 + RS-SEARCH-BYLEN
           END-IF
           PERFORM RS-ADD-SEARCHED-STR
           EXIT.

       RS-ADD-SEARCHED-FAILED.
           MOVE RS-STR(1:RS-STRLEN) TO RS-DEBUG-IN(1:RS-STRLEN)
           MOVE RS-STRLEN TO RS-DEBUG-INLEN
           PERFORM RS-RUST-DEBUG
           MOVE SPACES TO RS-STR
           STRING "failed: " RS-DEBUG-OUT(1:RS-DEBUG-LEN)
             DELIMITED BY SIZE INTO RS-STR
           END-STRING
           COMPUTE RS-STRLEN = 8 + RS-DEBUG-LEN
           PERFORM RS-ADD-SEARCHED-STR
           EXIT.

       RS-ADD-SEARCHED-STR.
           MOVE RS-STR(1:RS-STRLEN) TO RS-DEBUG-IN(1:RS-STRLEN)
           MOVE RS-STRLEN TO RS-DEBUG-INLEN
           CALL "JSON-ESCAPE" USING RS-DEBUG-IN RS-DEBUG-INLEN
             RS-ESC RS-ESCMAX RS-ESCLEN RS-JERR
           IF RS-SEARCHED-COUNT > 0
              STRING "," DELIMITED BY SIZE
                INTO RS-SEARCHED-JSON(RS-SEARCHED-LEN + 1:1)
              END-STRING
              ADD 1 TO RS-SEARCHED-LEN
           END-IF
           STRING '"' DELIMITED BY SIZE
             INTO RS-SEARCHED-JSON(RS-SEARCHED-LEN + 1:1)
           END-STRING
           ADD 1 TO RS-SEARCHED-LEN
           IF RS-ESCLEN > 0
              STRING RS-ESC(1:RS-ESCLEN) DELIMITED BY SIZE
                INTO RS-SEARCHED-JSON(RS-SEARCHED-LEN + 1:RS-ESCLEN)
              END-STRING
              ADD RS-ESCLEN TO RS-SEARCHED-LEN
           END-IF
           STRING '"' DELIMITED BY SIZE
             INTO RS-SEARCHED-JSON(RS-SEARCHED-LEN + 1:1)
           END-STRING
           ADD 1 TO RS-SEARCHED-LEN
           ADD 1 TO RS-SEARCHED-COUNT
           EXIT.

       RS-RUST-DEBUG.
           MOVE SPACES TO RS-DEBUG-OUT
           MOVE 0 TO RS-DEBUG-LEN
           MOVE '"' TO RS-DEBUG-OUT(1:1)
           MOVE 1 TO RS-DEBUG-LEN
           PERFORM VARYING RS-DEBUG-I FROM 1 BY 1
              UNTIL RS-DEBUG-I > RS-DEBUG-INLEN
              MOVE RS-DEBUG-IN(RS-DEBUG-I:1) TO RS-CH
              MOVE FUNCTION ORD(RS-CH) TO RS-DEBUG-ORD
              SUBTRACT 1 FROM RS-DEBUG-ORD
              EVALUATE RS-DEBUG-ORD
                 WHEN 34
                    MOVE X"5C22" TO RS-DEBUG-OUT(RS-DEBUG-LEN + 1:2)
                    ADD 2 TO RS-DEBUG-LEN
                 WHEN 92
                    MOVE X"5C5C" TO RS-DEBUG-OUT(RS-DEBUG-LEN + 1:2)
                    ADD 2 TO RS-DEBUG-LEN
                 WHEN 10
                    MOVE X"5C6E" TO RS-DEBUG-OUT(RS-DEBUG-LEN + 1:2)
                    ADD 2 TO RS-DEBUG-LEN
                 WHEN 13
                    MOVE X"5C72" TO RS-DEBUG-OUT(RS-DEBUG-LEN + 1:2)
                    ADD 2 TO RS-DEBUG-LEN
                 WHEN 9
                    MOVE X"5C74" TO RS-DEBUG-OUT(RS-DEBUG-LEN + 1:2)
                    ADD 2 TO RS-DEBUG-LEN
                 WHEN OTHER
                    MOVE RS-CH TO RS-DEBUG-OUT(RS-DEBUG-LEN + 1:1)
                    ADD 1 TO RS-DEBUG-LEN
              END-EVALUATE
           END-PERFORM
           MOVE '"' TO RS-DEBUG-OUT(RS-DEBUG-LEN + 1:1)
           ADD 1 TO RS-DEBUG-LEN
           EXIT.

       RS-FIND-ANSWER.
           MOVE 0 TO RS-HAS-ANSWER RS-ANSWERLEN RS-OMITTED-PRESENT
           MOVE 0 TO RS-OMITTED
           MOVE SPACES TO RS-ANSWER
           PERFORM VARYING RS-IDX FROM RS-COUNT BY -1
              UNTIL RS-IDX <= RS-BEFORE OR RS-HAS-ANSWER = 1
              PERFORM RS-LOAD-RECORD
              IF RS-NODE = 0
                 EXIT PERFORM
              END-IF
              IF RS-KIND = 5
                 MOVE "outcome" TO RS-KEY MOVE 7 TO RS-KEYLEN
                 PERFORM RS-LOOKUP-KEY
                 IF RS-CHILD > 0
                    MOVE RS-CHILD TO RS-SAVE1
                    MOVE RS-CHILD TO RS-NODE
                    MOVE "outcome" TO RS-KEY MOVE 7 TO RS-KEYLEN
                    PERFORM RS-GET-STR-KEY
                    IF RS-STRLEN = 5 AND RS-STR(1:5) = "model"
                       MOVE "text" TO RS-KEY MOVE 4 TO RS-KEYLEN
                       PERFORM RS-GET-STR-KEY
                       IF RS-CHILD > 0 AND RS-JERR = SPACES
                          PERFORM RS-TRIM-TEXT
                          IF RS-TRIM-LEN > 0
                             MOVE 1 TO RS-HAS-ANSWER
                             MOVE RS-TRIM-LEN TO RS-ANSWERLEN
                             MOVE RS-STR(RS-TRIM-S + 1:RS-TRIM-LEN)
                               TO RS-ANSWER(1:RS-TRIM-LEN)
                          END-IF
                       END-IF
                    END-IF
                 END-IF
              END-IF
           END-PERFORM
           IF RS-HAS-ANSWER = 1
              IF RS-ANSWERLEN > 24576
                 MOVE 24576 TO RS-UTF8-END
                 PERFORM UNTIL RS-UTF8-END <= 0 OR
                    FUNCTION ORD(RS-ANSWER(RS-UTF8-END + 1:1)) < 129 OR
                    FUNCTION ORD(RS-ANSWER(RS-UTF8-END + 1:1)) > 191
                    SUBTRACT 1 FROM RS-UTF8-END
                 END-PERFORM
                 COMPUTE RS-OMITTED = RS-ANSWERLEN - RS-UTF8-END
                 MOVE 1 TO RS-OMITTED-PRESENT
                 MOVE RS-UTF8-END TO RS-ANSWERLEN
              END-IF
           END-IF
           EXIT.

       RS-TRIM-TEXT.
           MOVE 0 TO RS-TRIM-S
           MOVE RS-STRLEN TO RS-TRIM-E
           PERFORM UNTIL RS-TRIM-S >= RS-TRIM-E
              MOVE RS-STR(RS-TRIM-S + 1:1) TO RS-CH
              MOVE FUNCTION ORD(RS-CH) TO RS-ORD
              SUBTRACT 1 FROM RS-ORD
              IF RS-ORD = 32 OR RS-ORD = 9 OR RS-ORD = 10 OR
                 RS-ORD = 13 OR RS-ORD = 11 OR RS-ORD = 12
                 ADD 1 TO RS-TRIM-S
              ELSE
                 EXIT PERFORM
              END-IF
           END-PERFORM
           PERFORM UNTIL RS-TRIM-E <= RS-TRIM-S
              MOVE RS-STR(RS-TRIM-E:1) TO RS-CH
              MOVE FUNCTION ORD(RS-CH) TO RS-ORD
              SUBTRACT 1 FROM RS-ORD
              IF RS-ORD = 32 OR RS-ORD = 9 OR RS-ORD = 10 OR
                 RS-ORD = 13 OR RS-ORD = 11 OR RS-ORD = 12
                 SUBTRACT 1 FROM RS-TRIM-E
              ELSE
                 EXIT PERFORM
              END-IF
           END-PERFORM
           COMPUTE RS-TRIM-LEN = RS-TRIM-E - RS-TRIM-S
           IF RS-TRIM-LEN < 0
              MOVE 0 TO RS-TRIM-LEN
           END-IF
           EXIT.

       RS-DERIVE-ENDING.
           MOVE 0 TO RS-ACTIVE-ASK RS-ASKED RS-OVER RS-NOTED
           MOVE 0 TO RS-OPEN-CNT RS-LAST-STATE RS-LAST-BYUSER
           MOVE SPACES TO RS-LAST-WHY
           MOVE 0 TO RS-LAST-WHYLEN
           MOVE 0 TO RS-ASK-TITLELEN
           MOVE 0 TO RS-TERMS-PAYER
           PERFORM VARYING RS-IDX FROM 1 BY 1 UNTIL RS-IDX > RS-COUNT
              PERFORM RS-LOAD-RECORD
              IF RS-NODE = 0
                 EXIT PERFORM
              END-IF
              EVALUATE RS-KIND
                 WHEN 2
                    PERFORM RS-ENDING-TERMS
                 WHEN 3
                    PERFORM RS-ENDING-SAY
                 WHEN 4
                    PERFORM RS-ENDING-INTENT
                 WHEN 5
                    PERFORM RS-ENDING-RECEIPT
                 WHEN 12
                    PERFORM RS-ENDING-END
                 WHEN 13
                    PERFORM RS-ENDING-ASK
                 WHEN 14
                    MOVE 0 TO RS-ACTIVE-ASK
                 WHEN 15
                    MOVE 0 TO RS-ACTIVE-ASK
              END-EVALUATE
           END-PERFORM
           IF RS-ACTIVE-ASK = 1
              MOVE "needs_you" TO RS-STATE-NAME
              IF RS-ASK-TITLELEN > 0
                 MOVE RS-ASK-TITLE(1:RS-ASK-TITLELEN) TO RS-WHY-BUF
              END-IF
              MOVE RS-ASK-TITLELEN TO RS-WHYLEN
              MOVE 1 TO RS-WHY-PRESENT
              MOVE 0 TO RS-BYUSER
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO RS-PROB-PRESENT
           MOVE 0 TO RS-PROB-LEN
           IF RS-OPEN-CNT > 0
              PERFORM RS-LOST-WHY
           END-IF
           IF RS-ASKED = 1 AND (RS-OVER = 0 OR RS-PROB-PRESENT = 1)
              MOVE 3 TO RS-LAST-STATE
              IF RS-PROB-PRESENT = 1
                 MOVE RS-PROB TO RS-LAST-WHY
                 MOVE RS-PROB-LEN TO RS-LAST-WHYLEN
              ELSE
                 MOVE "the thread ended before there was an answer"
                   TO RS-LAST-WHY
                 MOVE 43 TO RS-LAST-WHYLEN
              END-IF
              MOVE 0 TO RS-LAST-BYUSER
           END-IF
           IF RS-LAST-STATE = 0
              MOVE "stopped" TO RS-STATE-NAME
              MOVE "the thread contains no question" TO RS-WHY-BUF
              MOVE 31 TO RS-WHYLEN
              MOVE 1 TO RS-WHY-PRESENT
              MOVE 0 TO RS-BYUSER
              EXIT PARAGRAPH
           END-IF
           EVALUATE RS-LAST-STATE
              WHEN 1
                 MOVE "finished" TO RS-STATE-NAME
                 MOVE 0 TO RS-WHYLEN
                 MOVE 0 TO RS-WHY-PRESENT
                 MOVE 0 TO RS-BYUSER
              WHEN 2
                 MOVE "failed" TO RS-STATE-NAME
                 IF RS-LAST-WHYLEN > 0
                    MOVE RS-LAST-WHY(1:RS-LAST-WHYLEN)
                      TO RS-WHY-BUF
                 END-IF
                 MOVE RS-LAST-WHYLEN TO RS-WHYLEN
                 MOVE 1 TO RS-WHY-PRESENT
                 MOVE 0 TO RS-BYUSER
              WHEN OTHER
                 MOVE "stopped" TO RS-STATE-NAME
                 IF RS-LAST-WHYLEN > 0
                    MOVE RS-LAST-WHY(1:RS-LAST-WHYLEN)
                      TO RS-WHY-BUF
                 END-IF
                 MOVE RS-LAST-WHYLEN TO RS-WHYLEN
                 MOVE 1 TO RS-WHY-PRESENT
                 MOVE RS-LAST-BYUSER TO RS-BYUSER
           END-EVALUATE
           EXIT.

       RS-ENDING-TERMS.
           MOVE "route" TO RS-KEY MOVE 5 TO RS-KEYLEN
           PERFORM RS-LOOKUP-KEY
           IF RS-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           MOVE RS-CHILD TO RS-SAVE1
           MOVE RS-CHILD TO RS-NODE
           MOVE "billing" TO RS-KEY MOVE 7 TO RS-KEYLEN
           PERFORM RS-GET-STR-KEY
           IF RS-CHILD > 0 AND RS-JERR = SPACES
              EVALUATE TRUE
                 WHEN RS-STRLEN = 5 AND RS-STR(1:5) = "local"
                    MOVE 1 TO RS-TERMS-PAYER
                 WHEN RS-STRLEN = 12 AND
                      RS-STR(1:12) = "subscription"
                    MOVE 2 TO RS-TERMS-PAYER
                 WHEN OTHER
                    MOVE 3 TO RS-TERMS-PAYER
              END-EVALUATE
           END-IF
           MOVE RS-ROOT TO RS-NODE
           EXIT.

       RS-ENDING-SAY.
           MOVE 1 TO RS-ASKED
           MOVE 0 TO RS-OVER
           MOVE 0 TO RS-NOTED
           MOVE "note" TO RS-KEY MOVE 4 TO RS-KEYLEN
           PERFORM RS-LOOKUP-KEY
           IF RS-CHILD > 0
              CALL "JSON-TYPE" USING RS-CHILD RS-TYPE
              IF RS-TYPE = 3
                 MOVE 1 TO RS-NOTED
              END-IF
           END-IF
           MOVE 0 TO RS-OPEN-CNT
           MOVE 0 TO RS-LAST-STATE
           MOVE SPACES TO RS-LAST-WHY
           MOVE 0 TO RS-LAST-WHYLEN
           MOVE 0 TO RS-LAST-BYUSER
           EXIT.

       RS-ENDING-INTENT.
           MOVE "id" TO RS-KEY MOVE 2 TO RS-KEYLEN
           PERFORM RS-GET-STR-KEY
           MOVE RS-STR(1:RS-STRLEN) TO RS-ID-STR
           MOVE RS-STRLEN TO RS-ID-LEN
           MOVE "effect" TO RS-KEY MOVE 6 TO RS-KEYLEN
           PERFORM RS-LOOKUP-KEY
           IF RS-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           MOVE RS-CHILD TO RS-SAVE1
           MOVE RS-CHILD TO RS-NODE
           MOVE "effect" TO RS-KEY MOVE 6 TO RS-KEYLEN
           PERFORM RS-GET-STR-KEY
           MOVE RS-STR(1:RS-STRLEN) TO RS-INTENT-EFFECT
           MOVE RS-STRLEN TO RS-INTENT-EFFECTLEN
           IF RS-INTENT-EFFECTLEN = 5 AND
              RS-INTENT-EFFECT(1:5) = "model"
              MOVE 0 TO RS-OPEN-CNT
              MOVE 0 TO RS-OVER
              MOVE 0 TO RS-NOTED
              MOVE "billing" TO RS-KEY MOVE 7 TO RS-KEYLEN
              PERFORM RS-GET-STR-KEY
              EVALUATE TRUE
                 WHEN RS-CHILD > 0 AND RS-STRLEN = 5 AND
                      RS-STR(1:5) = "local"
                    MOVE 1 TO RS-PAYER-CODE
                 WHEN RS-CHILD > 0 AND RS-STRLEN = 12 AND
                      RS-STR(1:12) = "subscription"
                    MOVE 2 TO RS-PAYER-CODE
                 WHEN RS-CHILD > 0
                    MOVE 3 TO RS-PAYER-CODE
                 WHEN OTHER
                    MOVE "api" TO RS-KEY MOVE 3 TO RS-KEYLEN
                    PERFORM RS-GET-STR-KEY
                    IF RS-CHILD > 0 AND RS-STRLEN = 4 AND
                       RS-STR(1:4) = "chat"
                       IF RS-TERMS-PAYER NOT = 0
                          MOVE RS-TERMS-PAYER TO RS-PAYER-CODE
                       ELSE
                          MOVE 3 TO RS-PAYER-CODE
                       END-IF
                    ELSE
                       MOVE 2 TO RS-PAYER-CODE
                    END-IF
              END-EVALUATE
              MOVE 1 TO RS-OPEN-TYPE
              MOVE RS-PAYER-CODE TO RS-OPEN-PAYER
              PERFORM RS-OPEN-PUSH
              EXIT PARAGRAPH
           END-IF
           IF RS-INTENT-EFFECTLEN = 4 AND
              RS-INTENT-EFFECT(1:4) = "tool"
              MOVE 0 TO RS-OVER
              MOVE RS-SAVE1 TO RS-NODE
              MOVE "function" TO RS-KEY MOVE 8 TO RS-KEYLEN
              PERFORM RS-LOOKUP-KEY
              IF RS-CHILD > 0
                 MOVE RS-CHILD TO RS-SAVE1
                 MOVE "name" TO RS-KEY MOVE 4 TO RS-KEYLEN
                 MOVE RS-SAVE1 TO RS-NODE
                 PERFORM RS-GET-STR-KEY
                 IF RS-STRLEN = 8 AND RS-STR(1:8) = "ask_user"
                    EXIT PARAGRAPH
                 END-IF
              END-IF
              MOVE 2 TO RS-OPEN-TYPE
              MOVE 3 TO RS-OPEN-PAYER
              PERFORM RS-OPEN-PUSH
           END-IF
           EXIT.

       RS-OPEN-PUSH.
           IF RS-OPEN-CNT >= 1024
              EXIT PARAGRAPH
           END-IF
           ADD 1 TO RS-OPEN-CNT
           MOVE RS-ID-LEN TO RS-OP-LEN(RS-OPEN-CNT)
           MOVE RS-ID-STR(1:RS-ID-LEN) TO RS-OP-ID(RS-OPEN-CNT)
           MOVE RS-OPEN-TYPE TO RS-OP-TYPE(RS-OPEN-CNT)
           MOVE RS-OPEN-PAYER TO RS-OP-PAYER(RS-OPEN-CNT)
           EXIT.

       RS-OPEN-REMOVE.
           MOVE 0 TO RS-K
           PERFORM VARYING RS-I FROM 1 BY 1 UNTIL RS-I > RS-OPEN-CNT
              IF RS-OP-LEN(RS-I) = RS-ID-LEN AND
                 RS-OP-ID(RS-I)(1:RS-ID-LEN) =
                 RS-ID-STR(1:RS-ID-LEN)
                 MOVE RS-I TO RS-K
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF RS-K > 0
              PERFORM VARYING RS-I FROM RS-K BY 1
                 UNTIL RS-I >= RS-OPEN-CNT
                 MOVE RS-OP-ID(RS-I + 1) TO RS-OP-ID(RS-I)
                 MOVE RS-OP-LEN(RS-I + 1) TO RS-OP-LEN(RS-I)
                 MOVE RS-OP-TYPE(RS-I + 1) TO RS-OP-TYPE(RS-I)
                 MOVE RS-OP-PAYER(RS-I + 1) TO RS-OP-PAYER(RS-I)
              END-PERFORM
              SUBTRACT 1 FROM RS-OPEN-CNT
           END-IF
           EXIT.

       RS-LOST-WHY.
           IF RS-OPEN-CNT < 1
              MOVE 0 TO RS-PROB-PRESENT
              MOVE 0 TO RS-PROB-LEN
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO RS-PROB-PRESENT
           EVALUATE TRUE
              WHEN RS-OP-TYPE(RS-OPEN-CNT) = 2
                 STRING "command interrupted; execution and outcome"
                   " unknown" DELIMITED BY SIZE INTO RS-PROB
                 END-STRING
                 MOVE 50 TO RS-PROB-LEN
              WHEN RS-OP-PAYER(RS-OPEN-CNT) = 1
                 STRING "request interrupted; delivery and outcome"
                   " unknown" DELIMITED BY SIZE INTO RS-PROB
                 END-STRING
                 MOVE 49 TO RS-PROB-LEN
              WHEN RS-OP-PAYER(RS-OPEN-CNT) = 2
                 STRING "request interrupted; delivery and plan usage"
                   " unknown" DELIMITED BY SIZE INTO RS-PROB
                 END-STRING
                 MOVE 52 TO RS-PROB-LEN
              WHEN OTHER
                 STRING "request interrupted; delivery and cost"
                   " unknown" DELIMITED BY SIZE INTO RS-PROB
                 END-STRING
                 MOVE 46 TO RS-PROB-LEN
           END-EVALUATE
           EXIT.

       RS-ENDING-RECEIPT.
           MOVE "id" TO RS-KEY MOVE 2 TO RS-KEYLEN
           PERFORM RS-GET-STR-KEY
           MOVE RS-STR(1:RS-STRLEN) TO RS-ID-STR
           MOVE RS-STRLEN TO RS-ID-LEN
           PERFORM RS-OPEN-REMOVE
           MOVE "outcome" TO RS-KEY MOVE 7 TO RS-KEYLEN
           PERFORM RS-LOOKUP-KEY
           IF RS-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           MOVE RS-CHILD TO RS-SAVE1
           MOVE RS-CHILD TO RS-NODE
           MOVE "outcome" TO RS-KEY MOVE 7 TO RS-KEYLEN
           PERFORM RS-GET-STR-KEY
           MOVE 0 TO RS-OUTCOME-TYPE
           IF RS-STRLEN = 5 AND RS-STR(1:5) = "model"
              MOVE 1 TO RS-OUTCOME-TYPE
           END-IF
           IF RS-STRLEN = 4 AND RS-STR(1:4) = "tool"
              MOVE 2 TO RS-OUTCOME-TYPE
           END-IF
           IF RS-STRLEN = 6 AND RS-STR(1:6) = "search"
              MOVE 3 TO RS-OUTCOME-TYPE
           END-IF
           IF RS-STRLEN = 7 AND RS-STR(1:7) = "renewal"
              MOVE 4 TO RS-OUTCOME-TYPE
           END-IF
           IF RS-OUTCOME-TYPE = 1
              MOVE RS-SAVE1 TO RS-NODE
              PERFORM RS-RECEIPT-MODEL
           END-IF
           IF RS-OUTCOME-TYPE = 4
              MOVE RS-SAVE1 TO RS-NODE
              PERFORM RS-RECEIPT-RENEWAL
           END-IF
           EXIT.

       RS-RECEIPT-MODEL.
           MOVE "status" TO RS-KEY MOVE 6 TO RS-KEYLEN
           PERFORM RS-GET-STR-KEY
           MOVE RS-STR(1:RS-STRLEN) TO RS-STATUS
           MOVE RS-STRLEN TO RS-STATUSLEN
           MOVE "error" TO RS-KEY MOVE 5 TO RS-KEYLEN
           PERFORM RS-GET-STR-KEY
           MOVE 0 TO RS-ERROR-PRESENT
           MOVE 0 TO RS-ERROR-LEN
           IF RS-CHILD > 0 AND RS-JERR = SPACES
              MOVE 1 TO RS-ERROR-PRESENT
              MOVE RS-STRLEN TO RS-ERROR-LEN
              MOVE RS-STR(1:RS-STRLEN) TO RS-ERROR-STR
           END-IF
           MOVE "http_status" TO RS-KEY MOVE 11 TO RS-KEYLEN
           PERFORM RS-GET-INT-KEY
           MOVE 0 TO RS-HTTP-PRESENT
           IF RS-CHILD > 0 AND RS-OK = 1
              MOVE 1 TO RS-HTTP-PRESENT
              MOVE RS-VAL TO RS-HTTP-VAL
           END-IF
           MOVE "tool_calls" TO RS-KEY MOVE 10 TO RS-KEYLEN
           PERFORM RS-LOOKUP-KEY
           MOVE 0 TO RS-TOOLCALLS
           IF RS-CHILD > 0
              CALL "JSON-ARRAY-COUNT" USING RS-CHILD RS-TOOLCALLS
           END-IF
           MOVE "again_in" TO RS-KEY MOVE 8 TO RS-KEYLEN
           PERFORM RS-LOOKUP-KEY
           MOVE 0 TO RS-AGAIN-PRESENT
           IF RS-CHILD > 0
              CALL "JSON-TYPE" USING RS-CHILD RS-TYPE
              IF RS-TYPE = 4
                 MOVE 1 TO RS-AGAIN-PRESENT
              END-IF
           END-IF
           IF RS-STATUSLEN = 8 AND RS-STATUS(1:8) = "not_sent"
              PERFORM RS-REPLY-PROBLEM
              IF RS-PROB-LEN = 0
                 MOVE "nothing was sent" TO RS-PROB
                 MOVE 16 TO RS-PROB-LEN
              END-IF
              MOVE 2 TO RS-LAST-STATE
              MOVE RS-PROB TO RS-LAST-WHY
              MOVE RS-PROB-LEN TO RS-LAST-WHYLEN
              MOVE 0 TO RS-LAST-BYUSER
              MOVE 1 TO RS-OVER
              EXIT PARAGRAPH
           END-IF
           IF RS-AGAIN-PRESENT = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM RS-REPLY-PROBLEM
           IF RS-PROB-LEN > 0
              MOVE 2 TO RS-LAST-STATE
              MOVE RS-PROB TO RS-LAST-WHY
              MOVE RS-PROB-LEN TO RS-LAST-WHYLEN
              MOVE 0 TO RS-LAST-BYUSER
              MOVE 1 TO RS-OVER
              EXIT PARAGRAPH
           END-IF
           IF RS-TOOLCALLS = 0
              MOVE 1 TO RS-LAST-STATE
              MOVE SPACES TO RS-LAST-WHY
              MOVE 0 TO RS-LAST-WHYLEN
              MOVE 0 TO RS-LAST-BYUSER
              MOVE 1 TO RS-OVER
           END-IF
           EXIT.

       RS-REPLY-PROBLEM.
           MOVE 0 TO RS-PROB-PRESENT
           MOVE 0 TO RS-PROB-LEN
           MOVE SPACES TO RS-PROB
           MOVE SPACES TO RS-ERR-IN
           MOVE 0 TO RS-ERR-INLEN
           IF RS-ERROR-PRESENT = 1 AND RS-ERROR-LEN > 0
              MOVE RS-ERROR-STR(1:RS-ERROR-LEN)
                TO RS-ERR-IN(1:RS-ERROR-LEN)
              MOVE RS-ERROR-LEN TO RS-ERR-INLEN
              PERFORM RS-PLAIN-ERROR
           END-IF
           IF RS-HTTP-PRESENT = 1 AND RS-STATUSLEN = 7 AND
              RS-STATUS(1:7) = "refused"
              MOVE SPACES TO RS-PROB
              MOVE RS-HTTP-VAL TO RS-FMT-VAL
              PERFORM RS-FMT
              MOVE FUNCTION TRIM(RS-FMT-X) TO RS-FMT-X2
              MOVE 0 TO RS-APPEND-LEN
              PERFORM VARYING RS-I FROM 1 BY 1 UNTIL RS-I > 18
                 IF RS-FMT-X2(RS-I:1) = SPACE
                    EXIT PERFORM
                 END-IF
                 ADD 1 TO RS-APPEND-LEN
              END-PERFORM
              IF RS-ERR-OUTLEN > 0
                 STRING "the provider rejected the request, HTTP "
                   RS-FMT-X2(1:RS-APPEND-LEN) ": "
                   RS-ERR-OUT(1:RS-ERR-OUTLEN)
                   DELIMITED BY SIZE INTO RS-PROB
                 END-STRING
              ELSE
                 STRING "the provider rejected the request, HTTP "
                   RS-FMT-X2(1:RS-APPEND-LEN)
                   DELIMITED BY SIZE INTO RS-PROB
                 END-STRING
              END-IF
              MOVE RS-PROB TO RS-LENBUF
              PERFORM RS-TRAIL-LEN
              MOVE RS-LENBUF-LEN TO RS-PROB-LEN
              MOVE 1 TO RS-PROB-PRESENT
              EXIT PARAGRAPH
           END-IF
           IF RS-ERR-OUTLEN > 0
              MOVE RS-ERR-OUT(1:RS-ERR-OUTLEN) TO RS-PROB
              MOVE RS-ERR-OUTLEN TO RS-PROB-LEN
              MOVE 1 TO RS-PROB-PRESENT
              EXIT PARAGRAPH
           END-IF
           IF RS-STATUSLEN = 9 AND RS-STATUS(1:9) = "completed"
              EXIT PARAGRAPH
           END-IF
           MOVE "the last request returned no usable response"
             TO RS-PROB
           MOVE 44 TO RS-PROB-LEN
           MOVE 1 TO RS-PROB-PRESENT
           EXIT.

       RS-RECEIPT-RENEWAL.
           MOVE "error" TO RS-KEY MOVE 5 TO RS-KEYLEN
           PERFORM RS-GET-STR-KEY
           IF RS-CHILD > 0 AND RS-JERR = SPACES AND RS-STRLEN > 0
              MOVE RS-STR(1:RS-STRLEN) TO RS-ERR-IN(1:RS-STRLEN)
              MOVE RS-STRLEN TO RS-ERR-INLEN
              PERFORM RS-PLAIN-ERROR
              MOVE 2 TO RS-LAST-STATE
              MOVE RS-ERR-OUT(1:RS-ERR-OUTLEN) TO RS-LAST-WHY
              MOVE RS-ERR-OUTLEN TO RS-LAST-WHYLEN
              MOVE 0 TO RS-LAST-BYUSER
              MOVE 1 TO RS-OVER
           END-IF
           EXIT.

       RS-ENDING-END.
           MOVE 0 TO RS-OPEN-CNT
           MOVE 1 TO RS-OVER
           MOVE "why" TO RS-KEY MOVE 3 TO RS-KEYLEN
           PERFORM RS-GET-STR-KEY
           MOVE RS-STR(1:RS-STRLEN) TO RS-STATUS
           MOVE RS-STRLEN TO RS-STATUSLEN
           MOVE "detail" TO RS-KEY MOVE 6 TO RS-KEYLEN
           PERFORM RS-GET-STR-KEY
           MOVE RS-STR(1:RS-STRLEN) TO RS-ERR-IN(1:RS-STRLEN)
           MOVE RS-STRLEN TO RS-ERR-INLEN
           PERFORM RS-PLAIN-ERROR
           MOVE RS-ERR-OUT(1:RS-ERR-OUTLEN) TO RS-LAST-WHY
           MOVE RS-ERR-OUTLEN TO RS-LAST-WHYLEN
           EVALUATE TRUE
              WHEN RS-STATUSLEN = 7 AND RS-STATUS(1:7) = "stopped"
                 MOVE 3 TO RS-LAST-STATE
                 PERFORM RS-STOPPED-BY-USER
                 MOVE RS-STOPPED-FLAG TO RS-LAST-BYUSER
              WHEN RS-STATUSLEN = 5 AND RS-STATUS(1:5) = "limit"
                 MOVE 3 TO RS-LAST-STATE
                 MOVE 0 TO RS-LAST-BYUSER
              WHEN OTHER
                 MOVE 2 TO RS-LAST-STATE
                 MOVE 0 TO RS-LAST-BYUSER
           END-EVALUATE
           EXIT.

       RS-ENDING-ASK.
           MOVE 1 TO RS-ACTIVE-ASK
           MOVE "title" TO RS-KEY MOVE 5 TO RS-KEYLEN
           PERFORM RS-GET-STR-KEY
           IF RS-CHILD > 0
              MOVE RS-STR(1:RS-STRLEN) TO RS-ASK-TITLE
              MOVE RS-STRLEN TO RS-ASK-TITLELEN
           END-IF
           EXIT.

       RS-APPLY-RESULT-WHY.
           IF RS-BYUSER = 1
              MOVE "the user stopped it" TO RS-WHY-BUF
              MOVE 19 TO RS-WHYLEN
              MOVE 1 TO RS-WHY-PRESENT
           END-IF
           EXIT.

       RS-EMIT-NOT-SENT.
           MOVE SPACES TO RS-STATE-NAME
           MOVE "not sent" TO RS-STATE-NAME
           IF RS-SAIDLEN > 0
              MOVE RS-SAID(1:RS-SAIDLEN) TO RS-WHY-BUF
           END-IF
           MOVE RS-SAIDLEN TO RS-WHYLEN
           MOVE 1 TO RS-WHY-PRESENT
           MOVE 0 TO RS-HAS-ANSWER
           MOVE 0 TO RS-ANSWER-PRESENT
           MOVE 0 TO RS-UNFINISHED-PRESENT
           PERFORM RS-BUILD-RESULT
           EXIT.

       RS-BUILD-RESULT.
           MOVE SPACES TO RS-RESULT
           MOVE 0 TO RS-RESLEN
           MOVE "{" TO RS-RESULT(1:1)
           MOVE 1 TO RS-RESLEN
           MOVE "name" TO RS-FIELD-NAME
           PERFORM RS-APPEND-FIELD-NAME
           MOVE RS-NAME(1:RS-NAMELEN) TO RS-DEBUG-IN(1:RS-NAMELEN)
           MOVE RS-NAMELEN TO RS-DEBUG-INLEN
           PERFORM RS-APPEND-JSON-STRING
           PERFORM RS-APPEND-COMMA
           MOVE "state" TO RS-FIELD-NAME
           PERFORM RS-APPEND-FIELD-NAME
           MOVE RS-STATE-NAME TO RS-LENBUF
           PERFORM RS-TRAIL-LEN
           MOVE RS-LENBUF-LEN TO RS-DEBUG-INLEN
           IF RS-DEBUG-INLEN > 0
              MOVE RS-STATE-NAME(1:RS-DEBUG-INLEN)
                TO RS-DEBUG-IN(1:RS-DEBUG-INLEN)
           END-IF
           PERFORM RS-APPEND-JSON-STRING
           IF RS-WHY-PRESENT = 1
              PERFORM RS-APPEND-COMMA
              MOVE "why" TO RS-FIELD-NAME
           PERFORM RS-APPEND-FIELD-NAME
              IF RS-WHYLEN > 0
                 MOVE RS-WHY-BUF(1:RS-WHYLEN)
                   TO RS-DEBUG-IN(1:RS-WHYLEN)
              END-IF
              MOVE RS-WHYLEN TO RS-DEBUG-INLEN
              PERFORM RS-APPEND-JSON-STRING
           END-IF
           IF RS-HAS-ANSWER = 1
              IF RS-STATE-NAME = "finished"
                 PERFORM RS-APPEND-COMMA
                 MOVE "answer" TO RS-FIELD-NAME
           PERFORM RS-APPEND-FIELD-NAME
                 MOVE RS-ANSWER(1:RS-ANSWERLEN)
                   TO RS-DEBUG-IN(1:RS-ANSWERLEN)
                 MOVE RS-ANSWERLEN TO RS-DEBUG-INLEN
                 PERFORM RS-APPEND-JSON-STRING
              ELSE
                 PERFORM RS-APPEND-COMMA
                 MOVE "unfinished" TO RS-FIELD-NAME
           PERFORM RS-APPEND-FIELD-NAME
                 MOVE RS-ANSWER(1:RS-ANSWERLEN)
                   TO RS-DEBUG-IN(1:RS-ANSWERLEN)
                 MOVE RS-ANSWERLEN TO RS-DEBUG-INLEN
                 PERFORM RS-APPEND-JSON-STRING
              END-IF
           END-IF
           IF RS-OMITTED-PRESENT = 1
              PERFORM RS-APPEND-COMMA
              MOVE "omitted_bytes" TO RS-FIELD-NAME
           PERFORM RS-APPEND-FIELD-NAME
              MOVE RS-OMITTED TO RS-FMT-VAL
              PERFORM RS-APPEND-NUM
           END-IF
           IF RS-OUTSIDE = 1
              PERFORM RS-APPEND-COMMA
              MOVE "outside" TO RS-FIELD-NAME
           PERFORM RS-APPEND-FIELD-NAME
              STRING "true" DELIMITED BY SIZE
                INTO RS-RESULT(RS-RESLEN + 1:4)
              END-STRING
              ADD 4 TO RS-RESLEN
           END-IF
           IF RS-SEARCHED-COUNT > 0
              PERFORM RS-APPEND-COMMA
              MOVE "searched" TO RS-FIELD-NAME
           PERFORM RS-APPEND-FIELD-NAME
              STRING "[" RS-SEARCHED-JSON(1:RS-SEARCHED-LEN) "]"
                DELIMITED BY SIZE
                INTO RS-RESULT(RS-RESLEN + 1:
                     RS-SEARCHED-LEN + 2)
              END-STRING
              ADD RS-SEARCHED-LEN TO RS-RESLEN
              ADD 2 TO RS-RESLEN
           END-IF
           IF RS-SEARCHES > 0
              PERFORM RS-APPEND-COMMA
              MOVE "searches" TO RS-FIELD-NAME
           PERFORM RS-APPEND-FIELD-NAME
              MOVE RS-SEARCHES TO RS-FMT-VAL
              PERFORM RS-APPEND-NUM
           END-IF
           PERFORM RS-APPEND-COMMA
           MOVE "role" TO RS-FIELD-NAME
           PERFORM RS-APPEND-FIELD-NAME
           MOVE RS-ROLE(1:RS-ROLELEN) TO RS-DEBUG-IN(1:RS-ROLELEN)
           MOVE RS-ROLELEN TO RS-DEBUG-INLEN
           PERFORM RS-APPEND-JSON-STRING
           PERFORM RS-APPEND-COMMA
           MOVE "model" TO RS-FIELD-NAME
           PERFORM RS-APPEND-FIELD-NAME
           MOVE RS-MODEL(1:RS-MODELLEN) TO RS-DEBUG-IN(1:RS-MODELLEN)
           MOVE RS-MODELLEN TO RS-DEBUG-INLEN
           PERFORM RS-APPEND-JSON-STRING
           IF RS-EFFORT-PRESENT = 1
              PERFORM RS-APPEND-COMMA
              MOVE "effort" TO RS-FIELD-NAME
           PERFORM RS-APPEND-FIELD-NAME
              MOVE RS-EFFORT(1:RS-EFFORTLEN)
                TO RS-DEBUG-IN(1:RS-EFFORTLEN)
              MOVE RS-EFFORTLEN TO RS-DEBUG-INLEN
              PERFORM RS-APPEND-JSON-STRING
           END-IF
           PERFORM RS-APPEND-COMMA
           MOVE "requests" TO RS-FIELD-NAME
           PERFORM RS-APPEND-FIELD-NAME
           MOVE RS-REQUESTS TO RS-FMT-VAL
           PERFORM RS-APPEND-NUM
           PERFORM RS-APPEND-COMMA
           MOVE "cost" TO RS-FIELD-NAME
           PERFORM RS-APPEND-FIELD-NAME
           MOVE RS-COST(1:RS-COSTLEN) TO RS-DEBUG-IN(1:RS-COSTLEN)
           MOVE RS-COSTLEN TO RS-DEBUG-INLEN
           PERFORM RS-APPEND-JSON-STRING
           IF RS-DURPRESENT = 1
              PERFORM RS-APPEND-COMMA
              MOVE "duration_ms" TO RS-FIELD-NAME
           PERFORM RS-APPEND-FIELD-NAME
              MOVE RS-DURATION TO RS-FMT-VAL
              PERFORM RS-APPEND-NUM
           END-IF
           STRING "}" DELIMITED BY SIZE
             INTO RS-RESULT(RS-RESLEN + 1:1)
           END-STRING
           ADD 1 TO RS-RESLEN
           EXIT.

       RS-APPEND-COMMA.
           STRING "," DELIMITED BY SIZE
             INTO RS-RESULT(RS-RESLEN + 1:1)
           END-STRING
           ADD 1 TO RS-RESLEN
           EXIT.

       RS-APPEND-FIELD-NAME.
           MOVE 0 TO RS-FIELD-NAMELEN
           PERFORM VARYING RS-I FROM 1 BY 1 UNTIL RS-I > 64
              IF RS-FIELD-NAME(RS-I:1) = SPACE
                 EXIT PERFORM
              END-IF
              ADD 1 TO RS-FIELD-NAMELEN
           END-PERFORM
           STRING '"' DELIMITED BY SIZE
             INTO RS-RESULT(RS-RESLEN + 1:1)
           END-STRING
           ADD 1 TO RS-RESLEN
           STRING RS-FIELD-NAME(1:RS-FIELD-NAMELEN) DELIMITED BY SIZE
             INTO RS-RESULT(RS-RESLEN + 1:RS-FIELD-NAMELEN)
           END-STRING
           ADD RS-FIELD-NAMELEN TO RS-RESLEN
           STRING '":' DELIMITED BY SIZE
             INTO RS-RESULT(RS-RESLEN + 1:2)
           END-STRING
           ADD 2 TO RS-RESLEN
           EXIT.

       RS-APPEND-JSON-STRING.
           CALL "JSON-ESCAPE" USING RS-DEBUG-IN RS-DEBUG-INLEN
             RS-ESC RS-ESCMAX RS-ESCLEN RS-JERR
           STRING '"' DELIMITED BY SIZE
             INTO RS-RESULT(RS-RESLEN + 1:1)
           END-STRING
           ADD 1 TO RS-RESLEN
           IF RS-ESCLEN > 0
              STRING RS-ESC(1:RS-ESCLEN) DELIMITED BY SIZE
                INTO RS-RESULT(RS-RESLEN + 1:RS-ESCLEN)
              END-STRING
              ADD RS-ESCLEN TO RS-RESLEN
           END-IF
           STRING '"' DELIMITED BY SIZE
             INTO RS-RESULT(RS-RESLEN + 1:1)
           END-STRING
           ADD 1 TO RS-RESLEN
           EXIT.

       END PROGRAM RESULT.
