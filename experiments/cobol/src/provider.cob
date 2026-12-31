       IDENTIFICATION DIVISION.
       PROGRAM-ID. PROVIDER.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 PR-ARG PIC X(4096).
       01 PR-ARGSLEN PIC S9(9) COMP-5.
       01 PR-CALL-MODE PIC S9(4) COMP-5 VALUE 0.
       01 PR-HTTP-STATUS PIC S9(9) COMP-5.
       01 PR-HTTP-PRESENT PIC S9(4) COMP-5.
       01 PR-NOT-SENT PIC S9(4) COMP-5.
       01 PR-TRANSPORT-ERROR PIC S9(4) COMP-5.
       01 PR-RAWMAX PIC S9(9) COMP-5 VALUE 4194304.
       01 PR-LENBUF PIC X(4096).
       01 PR-LENBUF-LEN PIC S9(9) COMP-5.
       01 PR-TMP PIC X(4096).
       01 PR-TMPLEN PIC S9(9) COMP-5.
       01 PR-APPEND-LEN PIC S9(9) COMP-5.
       01 PR-IN PIC X(4194304).
       01 PR-INLEN PIC S9(9) COMP-5.
       01 PR-INMAX PIC S9(9) COMP-5 VALUE 4194304.
       01 PR-STR PIC X(1048576).
       01 PR-STRMAX PIC S9(9) COMP-5 VALUE 1048576.
       01 PR-STRLEN PIC S9(9) COMP-5.
       01 PR-STR2 PIC X(1048576).
       01 PR-STR2LEN PIC S9(9) COMP-5.
       01 PR-ESC PIC X(1048576).
       01 PR-ESCLEN PIC S9(9) COMP-5.
       01 PR-ESCMAX PIC S9(9) COMP-5 VALUE 1048576.
       01 PR-RAW PIC X(4194304).
       01 PR-RAWLEN PIC S9(9) COMP-5.
       01 PR-BODY PIC X(4194304).
       01 PR-BODYMAX PIC S9(9) COMP-5 VALUE 4194304.
       01 PR-BODYLEN PIC S9(9) COMP-5.
       01 PR-HEADERS PIC X(65536).
       01 PR-HDRLEN PIC S9(9) COMP-5.
       01 PR-LINE PIC X(65536).
       01 PR-LINELEN PIC S9(9) COMP-5.
       01 PR-NODE PIC S9(9) COMP-5.
       01 PR-ROOT PIC S9(9) COMP-5.
       01 PR-CHILD PIC S9(9) COMP-5.
       01 PR-SAVE1 PIC S9(9) COMP-5.
       01 PR-SAVE2 PIC S9(9) COMP-5.
       01 PR-SAVE3 PIC S9(9) COMP-5.
       01 PR-ITEM-NODE PIC S9(9) COMP-5.
       01 PR-KEY PIC X(256).
       01 PR-KEYLEN PIC S9(9) COMP-5.
       01 PR-VAL PIC S9(18) COMP-5.
       01 PR-OK PIC S9(9) COMP-5.
       01 PR-TYPE PIC S9(9) COMP-5.
       01 PR-JERR PIC X(32).
       01 PR-JERRPOS PIC S9(9) COMP-5.
       01 PR-I PIC S9(9) COMP-5.
       01 PR-J PIC S9(9) COMP-5.
       01 PR-K PIC S9(9) COMP-5.
       01 PR-N PIC S9(9) COMP-5.
       01 PR-CH PIC X.
       01 PR-ORD PIC S9(9) COMP-5.
       01 PR-FAIL PIC S9(4) COMP-5.
       01 PR-ERR PIC X(1024).
       01 PR-ERRPOS PIC S9(9) COMP-5.
       01 PR-BASEURL PIC X(1024).
       01 PR-BASEURLLEN PIC S9(9) COMP-5.
       01 PR-SCHEME PIC X(8).
       01 PR-SCHEMELEN PIC S9(9) COMP-5.
       01 PR-HOST PIC X(256).
       01 PR-HOSTLEN PIC S9(9) COMP-5.
       01 PR-PORT PIC S9(9) COMP-5.
       01 PR-BASEPATH PIC X(1024).
       01 PR-BASEPATHLEN PIC S9(9) COMP-5.
       01 PR-PATH PIC X(2048).
       01 PR-PATHLEN PIC S9(9) COMP-5.
       01 PR-MODEL PIC X(512).
       01 PR-MODELLEN PIC S9(9) COMP-5.
       01 PR-BILLING PIC X(32).
       01 PR-BILLINGLEN PIC S9(9) COMP-5.
       01 PR-STREAM PIC S9(4) COMP-5.
       01 PR-DRY-RUN PIC S9(4) COMP-5.
       01 PR-EFFORT PIC X(256).
       01 PR-EFFORTLEN PIC S9(9) COMP-5.
       01 PR-EFFORT-PRESENT PIC S9(4) COMP-5.
       01 PR-ONLY-FROM PIC X(256).
       01 PR-ONLY-FROMLEN PIC S9(9) COMP-5.
       01 PR-ONLY-AS PIC X(256).
       01 PR-ONLY-ASLEN PIC S9(9) COMP-5.
       01 PR-MAX-TOKENS PIC S9(18) COMP-5.
       01 PR-MAX-TOKENS-PRESENT PIC S9(4) COMP-5.
       01 PR-APIKEY PIC X(1024).
       01 PR-APIKEYLEN PIC S9(9) COMP-5.
       01 PR-TIMEOUT PIC S9(9) COMP-5.
       01 PR-USE-TLS PIC S9(9) COMP-5.
       01 PR-CONN PIC S9(9) COMP-5.
       01 PR-NETERR PIC S9(9) COMP-5.
       01 PR-REQ PIC X(4259840).
       01 PR-REQMAX PIC S9(9) COMP-5 VALUE 4259840.
       01 PR-REQLEN PIC S9(9) COMP-5.
       01 PR-WRITTEN PIC S9(9) COMP-5.
       01 PR-READBUF PIC X(65536).
       01 PR-READMAX PIC S9(9) COMP-5 VALUE 65536.
       01 PR-READN PIC S9(9) COMP-5.
       01 PR-EOF PIC S9(4) COMP-5.
       01 PR-STATUS PIC S9(9) COMP-5.
       01 PR-HDR-END PIC S9(9) COMP-5.
       01 PR-CHUNKED PIC S9(4) COMP-5.
       01 PR-CONTENT-LENGTH PIC S9(18) COMP-5.
       01 PR-CL-PRESENT PIC S9(4) COMP-5.
       01 PR-RETRY-AFTER PIC S9(18) COMP-5.
       01 PR-RETRY-PRESENT PIC S9(4) COMP-5.
       01 PR-RETRY-INVALID PIC S9(4) COMP-5.
       01 PR-SHOULD-RETRY-FALSE PIC S9(4) COMP-5.
       01 PR-RA-INT PIC S9(18) COMP-5.
       01 PR-RA-DIGIT-SEEN PIC S9(4) COMP-5.
       01 PR-RA-DOT PIC S9(4) COMP-5.
       01 PR-RA-FRAC-NONZERO PIC S9(4) COMP-5.
       01 PR-RA-DIGIT PIC S9(9) COMP-5.
       01 PR-TOOL-CHOICE PIC X(256).
       01 PR-TOOL-CHOICELEN PIC S9(9) COMP-5.
       01 PR-TOOL-CHOICE-PRESENT PIC S9(4) COMP-5.
       01 PR-RESP-MODEL PIC X(512).
       01 PR-RESP-MODELLEN PIC S9(9) COMP-5.
       01 PR-RESP-PROVIDER PIC X(256).
       01 PR-RESP-PROVIDERLEN PIC S9(9) COMP-5.
       01 PR-TEXT PIC X(1048576).
       01 PR-TEXTLEN PIC S9(9) COMP-5.
       01 PR-TOOLCALLS-JSON PIC X(1048576).
       01 PR-TOOLCALLS-LEN PIC S9(9) COMP-5.
       01 PR-PROMPT PIC S9(18) COMP-5.
       01 PR-COMPLETION PIC S9(18) COMP-5.
       01 PR-CACHED PIC S9(18) COMP-5.
       01 PR-REASONING PIC S9(18) COMP-5.
       01 PR-PROMPT-PRESENT PIC S9(4) COMP-5.
       01 PR-COMPLETION-PRESENT PIC S9(4) COMP-5.
       01 PR-CACHED-PRESENT PIC S9(4) COMP-5.
       01 PR-CACHED-INVALID PIC S9(4) COMP-5.
       01 PR-REASONING-PRESENT PIC S9(4) COMP-5.
       01 PR-REASONING-INVALID PIC S9(4) COMP-5.
       01 PR-BILL-STATUS PIC X(32).
       01 PR-BILL-STATUSLEN PIC S9(9) COMP-5.
       01 PR-BILL-REASON PIC X(128).
       01 PR-BILL-REASONLEN PIC S9(9) COMP-5.
       01 PR-COST-PICOS PIC 9(30) COMP-3.
       01 PR-COST-PRESENT PIC S9(4) COMP-5.
       01 PR-COST-INVALID PIC S9(4) COMP-5.
       01 PR-MATCH PIC S9(4) COMP-5.
       01 PR-ERROR-PRESENT PIC S9(4) COMP-5.
       01 PR-ERROR-STR PIC X(1024).
       01 PR-ERROR-LEN PIC S9(9) COMP-5.
       01 PR-AGAIN-IN PIC S9(18) COMP-5.
       01 PR-AGAIN-PRESENT PIC S9(4) COMP-5.
       01 PR-REPLY-STATUS PIC X(32).
       01 PR-REPLY-STATUSLEN PIC S9(9) COMP-5.
       01 PR-REPLY PIC X(1048576).
       01 PR-REPLYLEN PIC S9(9) COMP-5.
       01 PR-REPLYMAX PIC S9(9) COMP-5 VALUE 1048576.
       01 PR-FMT-VAL PIC 9(18) COMP-5.
       01 PR-FMT-D PIC Z(17)9.
       01 PR-FMT-X PIC X(18).
       01 PR-FMT-X2 PIC X(18).
       01 PR-NUM-STR PIC X(32).
       01 PR-NUM-STRLEN PIC S9(9) COMP-5.
       01 PR-MESSAGES-NODE PIC S9(9) COMP-5.
       01 PR-TOOLS-NODE PIC S9(9) COMP-5.
       01 PR-TOOLS-PRESENT PIC S9(4) COMP-5.
       01 PR-ROUTE-NODE PIC S9(9) COMP-5.
       01 PR-MSG-COUNT PIC S9(9) COMP-5.
       01 PR-MSG-IDX PIC S9(9) COMP-5.
       01 PR-MSG-NODE PIC S9(9) COMP-5.
       01 PR-TOOL-COUNT PIC S9(9) COMP-5.
       01 PR-TOOL-IDX PIC S9(9) COMP-5.
       01 PR-TOOL-NODE PIC S9(9) COMP-5.
       01 PR-SSE-DONE PIC S9(4) COMP-5.
       01 PR-CHUNK-USAGE PIC S9(4) COMP-5.
       01 PR-USAGE-SEEN PIC S9(4) COMP-5.
       01 PR-FINISH-PRESENT PIC S9(4) COMP-5.
       01 PR-FINISH-REASON PIC X(256).
       01 PR-FINISH-REASONLEN PIC S9(9) COMP-5.
       01 PR-DATA-START PIC S9(9) COMP-5.
       01 PR-VSTART PIC S9(9) COMP-5.
       01 PR-DATA-LEN PIC S9(9) COMP-5.
       01 PR-USE-BODY PIC S9(4) COMP-5.
       01 PR-CHUNK-SIZE PIC S9(18) COMP-5.
       01 PR-CHUNK-OFF PIC S9(9) COMP-5.
       01 PR-HEX-OK PIC S9(4) COMP-5.
       01 PR-HEX-VAL PIC S9(18) COMP-5.
       01 PR-HEX-CH PIC X.
       01 PR-HEX-ORD PIC S9(9) COMP-5.
       01 PR-COST-RAW PIC X(128).
       01 PR-COST-RAWLEN PIC S9(9) COMP-5.
       01 PR-COST-EXP PIC S9(9) COMP-5.
       01 PR-COST-DOT PIC S9(4) COMP-5.
       01 PR-COST-DIGIT-SEEN PIC S9(4) COMP-5.
       01 PR-COST-NEG PIC S9(4) COMP-5.
       01 PR-COST-OK PIC S9(4) COMP-5.
       01 PR-COST-DIGIT PIC S9(9) COMP-5.
       01 PR-COST-SCALE PIC S9(9) COMP-5.
       01 PR-ESC-IN PIC X(1048576).
       01 PR-ESC-INLEN PIC S9(9) COMP-5.
       LINKAGE SECTION.
       01 L-PROFILE PIC X(4194304).
       01 L-PROFILELEN PIC S9(9) COMP-5.
       01 L-OUT PIC X(1048576).
       01 L-OUTMAX PIC S9(9) COMP-5.
       01 L-OUTLEN PIC S9(9) COMP-5.
       01 L-ERR PIC X(512).
       01 L-REQBODY PIC X(4194304).
       01 L-REQBODYMAX PIC S9(9) COMP-5.
       01 L-REQBODYLEN PIC S9(9) COMP-5.
       PROCEDURE DIVISION.
           MOVE 0 TO PR-CALL-MODE
           ACCEPT PR-ARG FROM COMMAND-LINE
           PERFORM PR-INIT
           PERFORM PR-READ-PROFILE
           PERFORM PR-FINISH-CALL
           GOBACK.

           ENTRY "PROVIDER-CALL" USING L-PROFILE L-PROFILELEN
                 L-OUT L-OUTMAX L-OUTLEN L-ERR
                 L-REQBODY L-REQBODYMAX L-REQBODYLEN.
           MOVE 1 TO PR-CALL-MODE
           PERFORM PR-INIT
           MOVE SPACES TO L-ERR
           MOVE 0 TO L-OUTLEN
           MOVE 0 TO L-REQBODYLEN
           IF L-PROFILELEN < 0 OR L-PROFILELEN > PR-INMAX
              MOVE "provider profile too large" TO PR-ERR
              MOVE 1 TO PR-FAIL
              PERFORM PR-FINISH-CALL
              GOBACK
           END-IF
           IF L-PROFILELEN > 0
              MOVE L-PROFILE(1:L-PROFILELEN)
                TO PR-IN(1:L-PROFILELEN)
           END-IF
           MOVE L-PROFILELEN TO PR-INLEN
           PERFORM PR-PARSE-PROFILE
           PERFORM PR-FINISH-CALL
           GOBACK.

       PR-FINISH-CALL.
           IF PR-FAIL = 1
              PERFORM PR-EMIT-ERROR
              EXIT PARAGRAPH
           END-IF
           PERFORM PR-BUILD-REQUEST
           IF PR-FAIL = 1
              PERFORM PR-EMIT-ERROR
              EXIT PARAGRAPH
           END-IF
           IF PR-CALL-MODE = 1
              IF PR-BODYLEN > L-REQBODYMAX OR
                 PR-BODYLEN > PR-BODYMAX
                 MOVE "resource_limit: request too large" TO PR-ERR
                 MOVE 1 TO PR-FAIL
                 PERFORM PR-EMIT-ERROR
                 EXIT PARAGRAPH
              END-IF
              IF PR-BODYLEN > 0
                 MOVE PR-BODY(1:PR-BODYLEN)
                   TO L-REQBODY(1:PR-BODYLEN)
              END-IF
              MOVE PR-BODYLEN TO L-REQBODYLEN
           END-IF
           IF PR-DRY-RUN = 1
              IF PR-CALL-MODE = 1
                 MOVE 0 TO L-OUTLEN
                 MOVE SPACES TO L-ERR
              END-IF
              EXIT PARAGRAPH
           END-IF
           PERFORM PR-SEND-REQUEST
           IF PR-NOT-SENT = 1
              PERFORM PR-EMIT-REPLY
              EXIT PARAGRAPH
           END-IF
           IF PR-FAIL = 1
              IF PR-TRANSPORT-ERROR = 1
                 PERFORM PR-EMIT-TRANSPORT-ERROR
              ELSE
                 PERFORM PR-EMIT-ERROR
              END-IF
              EXIT PARAGRAPH
           END-IF
           PERFORM PR-PARSE-RESPONSE
           IF PR-FAIL = 1
              PERFORM PR-EMIT-ERROR
              EXIT PARAGRAPH
           END-IF
           PERFORM PR-EMIT-REPLY
           EXIT.

       PR-INIT.
           MOVE SPACES TO PR-ERR PR-BASEURL PR-HOST PR-SCHEME
           MOVE SPACES TO PR-BASEPATH PR-PATH PR-MODEL PR-BILLING
           MOVE SPACES TO PR-EFFORT PR-ONLY-FROM PR-ONLY-AS
           MOVE SPACES TO PR-APIKEY PR-TEXT PR-RESP-MODEL
           MOVE SPACES TO PR-RESP-PROVIDER PR-ERROR-STR
           MOVE SPACES TO PR-REPLY PR-BILL-STATUS
           MOVE SPACES TO PR-REPLY-STATUS PR-KEY PR-LINE
           MOVE SPACES TO PR-TMP PR-LENBUF PR-JERR PR-COST-RAW
           MOVE SPACES TO PR-FMT-X PR-FMT-X2 PR-NUM-STR
           MOVE 0 TO PR-FAIL PR-TRANSPORT-ERROR PR-USE-TLS
           MOVE 0 TO PR-PORT PR-TIMEOUT
           MOVE 0 TO PR-STREAM PR-DRY-RUN
           MOVE 0 TO PR-EFFORT-PRESENT PR-MAX-TOKENS-PRESENT
           MOVE 0 TO PR-APIKEYLEN PR-ONLY-FROMLEN PR-ONLY-ASLEN
           MOVE 0 TO PR-TEXTLEN PR-TOOLCALLS-LEN
           MOVE 0 TO PR-PROMPT-PRESENT PR-COMPLETION-PRESENT
           MOVE 0 TO PR-CACHED-PRESENT PR-REASONING-PRESENT
           MOVE 0 TO PR-CACHED-INVALID PR-REASONING-INVALID
           MOVE 0 TO PR-COST-PRESENT PR-COST-INVALID PR-ERROR-PRESENT
           MOVE 0 TO PR-MATCH
           MOVE 0 TO PR-AGAIN-PRESENT PR-TOOLS-PRESENT
           MOVE 0 TO PR-COST-PICOS
           MOVE 0 TO PR-PROMPT PR-COMPLETION PR-CACHED
           MOVE 0 TO PR-REASONING PR-AGAIN-IN PR-ERROR-LEN
           MOVE 0 TO PR-HTTP-STATUS PR-STATUS PR-HDR-END
           MOVE 0 TO PR-RAWLEN PR-BODYLEN PR-REQLEN PR-WRITTEN
           MOVE 0 TO PR-READN PR-EOF PR-NETERR PR-HDRLEN
           MOVE 0 TO PR-LINELEN PR-NODE PR-ROOT PR-CHILD
           MOVE 0 TO PR-SAVE1 PR-SAVE2 PR-SAVE3 PR-ITEM-NODE
           MOVE 0 TO PR-KEYLEN
           MOVE 0 TO PR-VAL PR-OK PR-TYPE PR-JERRPOS
           MOVE 0 TO PR-I PR-J PR-K PR-N PR-ORD PR-ERRPOS
           MOVE 0 TO PR-BASEURLLEN PR-SCHEMELEN PR-HOSTLEN
           MOVE 0 TO PR-BASEPATHLEN PR-PATHLEN PR-MODELLEN
           MOVE 0 TO PR-BILLINGLEN PR-EFFORTLEN PR-MAX-TOKENS
           MOVE 0 TO PR-RESP-MODELLEN PR-RESP-PROVIDERLEN
           MOVE 0 TO PR-BILL-STATUSLEN PR-REPLY-STATUSLEN
           MOVE 0 TO PR-REPLYLEN PR-ARGSLEN PR-INLEN
           MOVE 0 TO PR-STRLEN PR-STR2LEN PR-ESCLEN
           MOVE 0 TO PR-ESC-INLEN PR-LENBUF-LEN PR-TMPLEN
           MOVE 0 TO PR-APPEND-LEN PR-FMT-VAL PR-NUM-STRLEN
           MOVE 0 TO PR-MESSAGES-NODE PR-TOOLS-NODE PR-ROUTE-NODE
           MOVE 0 TO PR-MSG-COUNT PR-MSG-IDX PR-MSG-NODE
           MOVE 0 TO PR-TOOL-COUNT PR-TOOL-IDX PR-TOOL-NODE
           MOVE 0 TO PR-SSE-DONE PR-DATA-START PR-DATA-LEN PR-VSTART
           MOVE 0 TO PR-USAGE-SEEN
           MOVE 0 TO PR-USE-BODY PR-CHUNK-SIZE PR-CHUNK-OFF
           MOVE 0 TO PR-HEX-OK PR-HEX-VAL PR-HEX-ORD
           MOVE 0 TO PR-CHUNKED PR-CL-PRESENT PR-CONTENT-LENGTH
           MOVE 0 TO PR-RETRY-AFTER PR-RETRY-PRESENT
           MOVE 0 TO PR-RETRY-INVALID PR-SHOULD-RETRY-FALSE
           MOVE 0 TO PR-RA-INT PR-RA-DIGIT-SEEN PR-RA-DOT
           MOVE 0 TO PR-RA-FRAC-NONZERO PR-RA-DIGIT
           MOVE SPACES TO PR-TOOL-CHOICE
           MOVE 0 TO PR-TOOL-CHOICELEN PR-TOOL-CHOICE-PRESENT
           MOVE 0 TO PR-COST-RAWLEN PR-COST-EXP PR-COST-DOT
           MOVE 0 TO PR-COST-DIGIT-SEEN
           MOVE 0 TO PR-COST-NEG PR-COST-OK PR-COST-DIGIT
           MOVE 0 TO PR-COST-SCALE
           MOVE SPACE TO PR-CH PR-HEX-CH
           MOVE 5000 TO PR-TIMEOUT
           MOVE -1 TO PR-CONN
           EXIT.

       PR-READ-PROFILE.
           MOVE 0 TO PR-ARGSLEN
           PERFORM VARYING PR-I FROM 4096 BY -1 UNTIL PR-I < 1 OR
              PR-ARG(PR-I:1) NOT = SPACE
              CONTINUE
           END-PERFORM
           MOVE PR-I TO PR-ARGSLEN
           CALL "sp_read_file" USING PR-ARG PR-ARGSLEN PR-IN
             PR-INMAX PR-INLEN RETURNING PR-OK
           IF PR-OK NOT = 0
              MOVE "cannot read provider profile" TO PR-ERR
              MOVE 1 TO PR-FAIL
              EXIT PARAGRAPH
           END-IF
           PERFORM PR-PARSE-PROFILE
           EXIT.

       PR-PARSE-PROFILE.
           CALL "JSON-PARSE" USING PR-IN PR-INLEN PR-ROOT PR-JERR
             PR-JERRPOS
           IF PR-ROOT = 0
              MOVE "invalid provider profile JSON" TO PR-ERR
              MOVE 1 TO PR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE PR-ROOT TO PR-NODE
           MOVE "timeout_ms" TO PR-KEY MOVE 10 TO PR-KEYLEN
           PERFORM PR-GET-INT-KEY
           IF PR-CHILD > 0 AND PR-OK = 1 AND PR-VAL > 0
              MOVE PR-VAL TO PR-TIMEOUT
           END-IF
           MOVE "api_key" TO PR-KEY MOVE 7 TO PR-KEYLEN
           PERFORM PR-GET-STR-KEY
           IF PR-CHILD > 0 AND PR-STRLEN > 0
              MOVE PR-STR(1:PR-STRLEN) TO PR-APIKEY(1:PR-STRLEN)
              MOVE PR-STRLEN TO PR-APIKEYLEN
           END-IF
           MOVE "messages" TO PR-KEY MOVE 8 TO PR-KEYLEN
           PERFORM PR-LOOKUP-KEY
           IF PR-CHILD = 0
              MOVE "provider profile requires messages" TO PR-ERR
              MOVE 1 TO PR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE PR-CHILD TO PR-MESSAGES-NODE
           MOVE "tools" TO PR-KEY MOVE 5 TO PR-KEYLEN
           PERFORM PR-LOOKUP-KEY
           IF PR-CHILD > 0
              CALL "JSON-TYPE" USING PR-CHILD PR-TYPE
              IF PR-TYPE = 2
                 MOVE PR-CHILD TO PR-TOOLS-NODE
                 MOVE 1 TO PR-TOOLS-PRESENT
              END-IF
           END-IF
           MOVE "dry_run" TO PR-KEY MOVE 7 TO PR-KEYLEN
           PERFORM PR-GET-BOOL-KEY
           IF PR-CHILD > 0 AND PR-OK = 1 AND PR-VAL = 1
              MOVE 1 TO PR-DRY-RUN
           END-IF
           MOVE "route" TO PR-KEY MOVE 5 TO PR-KEYLEN
           PERFORM PR-LOOKUP-KEY
           IF PR-CHILD = 0
              MOVE "provider profile requires route" TO PR-ERR
              MOVE 1 TO PR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE PR-CHILD TO PR-ROUTE-NODE
           MOVE PR-CHILD TO PR-NODE
           MOVE "base_url" TO PR-KEY MOVE 8 TO PR-KEYLEN
           PERFORM PR-GET-STR-KEY
           IF PR-CHILD = 0 OR PR-STRLEN < 1
              MOVE "route requires base_url" TO PR-ERR
              MOVE 1 TO PR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE PR-STR(1:PR-STRLEN) TO PR-BASEURL(1:PR-STRLEN)
           MOVE PR-STRLEN TO PR-BASEURLLEN
           MOVE "model" TO PR-KEY MOVE 5 TO PR-KEYLEN
           PERFORM PR-GET-STR-KEY
           IF PR-CHILD = 0 OR PR-STRLEN < 1
              MOVE "route requires model" TO PR-ERR
              MOVE 1 TO PR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE PR-STR(1:PR-STRLEN) TO PR-MODEL(1:PR-STRLEN)
           MOVE PR-STRLEN TO PR-MODELLEN
           MOVE "billing" TO PR-KEY MOVE 7 TO PR-KEYLEN
           PERFORM PR-GET-STR-KEY
           IF PR-CHILD > 0
              MOVE PR-STR(1:PR-STRLEN) TO PR-BILLING(1:PR-STRLEN)
              MOVE PR-STRLEN TO PR-BILLINGLEN
           ELSE
              MOVE "local" TO PR-BILLING
              MOVE 5 TO PR-BILLINGLEN
           END-IF
           MOVE "stream" TO PR-KEY MOVE 6 TO PR-KEYLEN
           PERFORM PR-GET-BOOL-KEY
           IF PR-CHILD > 0 AND PR-OK = 1 AND PR-VAL = 1
              MOVE 1 TO PR-STREAM
           END-IF
           MOVE "tool_choice" TO PR-KEY MOVE 11 TO PR-KEYLEN
           PERFORM PR-GET-STR-KEY
           IF PR-CHILD > 0 AND PR-STRLEN > 0
              IF PR-STRLEN > 256
                 MOVE "route tool_choice too long" TO PR-ERR
                 MOVE 1 TO PR-FAIL
                 EXIT PARAGRAPH
              END-IF
              MOVE PR-STR(1:PR-STRLEN)
                TO PR-TOOL-CHOICE(1:PR-STRLEN)
              MOVE PR-STRLEN TO PR-TOOL-CHOICELEN
              MOVE 1 TO PR-TOOL-CHOICE-PRESENT
           END-IF
           MOVE "effort" TO PR-KEY MOVE 6 TO PR-KEYLEN
           PERFORM PR-GET-STR-KEY
           IF PR-CHILD > 0 AND PR-STRLEN > 0
              MOVE PR-STR(1:PR-STRLEN) TO PR-EFFORT(1:PR-STRLEN)
              MOVE PR-STRLEN TO PR-EFFORTLEN
              MOVE 1 TO PR-EFFORT-PRESENT
           END-IF
           MOVE "only_from" TO PR-KEY MOVE 9 TO PR-KEYLEN
           PERFORM PR-GET-STR-KEY
           IF PR-CHILD > 0 AND PR-STRLEN > 0
              MOVE PR-STR(1:PR-STRLEN) TO PR-ONLY-FROM(1:PR-STRLEN)
              MOVE PR-STRLEN TO PR-ONLY-FROMLEN
           END-IF
           MOVE "only_as" TO PR-KEY MOVE 7 TO PR-KEYLEN
           PERFORM PR-GET-STR-KEY
           IF PR-CHILD > 0 AND PR-STRLEN > 0
              MOVE PR-STR(1:PR-STRLEN) TO PR-ONLY-AS(1:PR-STRLEN)
              MOVE PR-STRLEN TO PR-ONLY-ASLEN
           END-IF
           MOVE "max_tokens" TO PR-KEY MOVE 10 TO PR-KEYLEN
           PERFORM PR-GET-INT-KEY
           IF PR-CHILD > 0 AND PR-OK = 1 AND PR-VAL > 0
              MOVE PR-VAL TO PR-MAX-TOKENS
              MOVE 1 TO PR-MAX-TOKENS-PRESENT
           END-IF
           PERFORM PR-PARSE-URL
           EXIT.

       PR-PARSE-URL.
           MOVE 0 TO PR-I
           PERFORM VARYING PR-J FROM 1 BY 1
              UNTIL PR-J + 2 > PR-BASEURLLEN
              IF PR-BASEURL(PR-J:3) = "://"
                 MOVE PR-J TO PR-I
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF PR-I = 0
              MOVE "base_url must begin with http:// or https://"
                TO PR-ERR
              MOVE 1 TO PR-FAIL
              EXIT PARAGRAPH
           END-IF
           COMPUTE PR-SCHEMELEN = PR-I - 1
           MOVE PR-BASEURL(1:PR-SCHEMELEN) TO PR-SCHEME
           EVALUATE PR-SCHEME(1:PR-SCHEMELEN)
              WHEN "http"
                 MOVE 0 TO PR-USE-TLS
                 MOVE 80 TO PR-PORT
              WHEN "https"
                 MOVE 1 TO PR-USE-TLS
                 MOVE 443 TO PR-PORT
              WHEN OTHER
                 MOVE "unsupported URL scheme" TO PR-ERR
                 MOVE 1 TO PR-FAIL
                 EXIT PARAGRAPH
           END-EVALUATE
           COMPUTE PR-J = PR-I + 3
           MOVE 0 TO PR-K
           PERFORM VARYING PR-I FROM PR-J BY 1
              UNTIL PR-I > PR-BASEURLLEN
              IF PR-BASEURL(PR-I:1) = "/"
                 MOVE PR-I TO PR-K
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF PR-K = 0
              COMPUTE PR-HOSTLEN = PR-BASEURLLEN - PR-J + 1
              MOVE PR-BASEURL(PR-J:PR-HOSTLEN) TO PR-TMP
              MOVE 0 TO PR-BASEPATHLEN
           ELSE
              COMPUTE PR-HOSTLEN = PR-K - PR-J
              MOVE PR-BASEURL(PR-J:PR-HOSTLEN) TO PR-TMP
              COMPUTE PR-BASEPATHLEN = PR-BASEURLLEN - PR-K + 1
              MOVE PR-BASEURL(PR-K:PR-BASEPATHLEN) TO PR-BASEPATH
           END-IF
           MOVE 0 TO PR-I
           PERFORM VARYING PR-J FROM 1 BY 1 UNTIL PR-J > PR-HOSTLEN
              IF PR-TMP(PR-J:1) = ":"
                 MOVE PR-J TO PR-I
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF PR-I = 0
              MOVE PR-TMP(1:PR-HOSTLEN) TO PR-HOST
           ELSE
              MOVE PR-TMP(1:PR-I - 1) TO PR-HOST
              COMPUTE PR-N = PR-HOSTLEN - PR-I
              MOVE 0 TO PR-PORT
              PERFORM VARYING PR-J FROM 1 BY 1 UNTIL PR-J > PR-N
                 MOVE PR-TMP(PR-I + PR-J:1) TO PR-CH
                 MOVE FUNCTION ORD(PR-CH) TO PR-ORD
                 SUBTRACT 1 FROM PR-ORD
                 IF PR-ORD < 48 OR PR-ORD > 57
                    MOVE "invalid port in base_url" TO PR-ERR
                    MOVE 1 TO PR-FAIL
                    EXIT PARAGRAPH
                 END-IF
                 COMPUTE PR-PORT = PR-PORT * 10 + PR-ORD - 48
              END-PERFORM
              COMPUTE PR-HOSTLEN = PR-I - 1
           END-IF
           MOVE SPACES TO PR-PATH
           IF PR-BASEPATHLEN > 0
              MOVE PR-BASEPATH(1:PR-BASEPATHLEN) TO PR-PATH
              MOVE PR-BASEPATHLEN TO PR-PATHLEN
              IF PR-PATH(PR-PATHLEN:1) = "/"
                 SUBTRACT 1 FROM PR-PATHLEN
              END-IF
           ELSE
              MOVE 0 TO PR-PATHLEN
           END-IF
           MOVE SPACES TO PR-TMP
           STRING PR-PATH(1:PR-PATHLEN) "/chat/completions"
             DELIMITED BY SIZE INTO PR-TMP
           END-STRING
           MOVE SPACES TO PR-PATH
           MOVE PR-TMP TO PR-PATH
           MOVE 0 TO PR-PATHLEN
           PERFORM VARYING PR-J FROM 2048 BY -1 UNTIL PR-J < 1
              IF PR-PATH(PR-J:1) NOT = SPACE
                 MOVE PR-J TO PR-PATHLEN
                 EXIT PERFORM
              END-IF
           END-PERFORM
           EXIT.

       PR-LOOKUP-KEY.
           CALL "JSON-FIND" USING PR-NODE PR-KEY PR-KEYLEN PR-CHILD
           EXIT.

       PR-GET-STR-KEY.
           MOVE SPACES TO PR-STR
           MOVE 0 TO PR-STRLEN
           MOVE SPACES TO PR-JERR
           PERFORM PR-LOOKUP-KEY
           IF PR-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-GET-STRING" USING PR-CHILD PR-STR PR-STRMAX
             PR-STRLEN PR-JERR
           EXIT.

       PR-GET-INT-KEY.
           MOVE 0 TO PR-VAL
           MOVE 0 TO PR-OK
           PERFORM PR-LOOKUP-KEY
           IF PR-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-GET-INT" USING PR-CHILD PR-VAL PR-OK
           EXIT.

       PR-GET-BOOL-KEY.
           MOVE 0 TO PR-OK
           MOVE 0 TO PR-VAL
           PERFORM PR-LOOKUP-KEY
           IF PR-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-GET-BOOL" USING PR-CHILD PR-VAL PR-OK
           EXIT.

       PR-ABSORB-IDENTITY.
           MOVE PR-NODE TO PR-SAVE3
           MOVE "model" TO PR-KEY
           MOVE 5 TO PR-KEYLEN
           PERFORM PR-LOOKUP-KEY
           IF PR-CHILD > 0
              CALL "JSON-TYPE" USING PR-CHILD PR-TYPE
              IF PR-TYPE = 7
                 CONTINUE
              ELSE
                 IF PR-TYPE NOT = 3
                    MOVE "invalid reply: model is not text"
                      TO PR-ERR
                    MOVE 1 TO PR-FAIL
                    EXIT PARAGRAPH
                 END-IF
                 MOVE SPACES TO PR-STR
                 MOVE 0 TO PR-STRLEN
                 CALL "JSON-GET-STRING" USING PR-CHILD PR-STR
                   512 PR-STRLEN PR-JERR
                 IF FUNCTION TRIM(PR-JERR) NOT = SPACES
                    MOVE "invalid reply: model is not text"
                      TO PR-ERR
                    MOVE 1 TO PR-FAIL
                    EXIT PARAGRAPH
                 END-IF
                 IF PR-STRLEN > 0
                    IF PR-RESP-MODELLEN > 0
                       IF PR-RESP-MODELLEN NOT = PR-STRLEN
                          MOVE "conflicting response model"
                            TO PR-ERR
                          MOVE 1 TO PR-FAIL
                          EXIT PARAGRAPH
                       END-IF
                       IF PR-RESP-MODEL(1:PR-RESP-MODELLEN)
                          NOT = PR-STR(1:PR-STRLEN)
                          MOVE "conflicting response model"
                            TO PR-ERR
                          MOVE 1 TO PR-FAIL
                          EXIT PARAGRAPH
                       END-IF
                    ELSE
                       MOVE PR-STR(1:PR-STRLEN)
                         TO PR-RESP-MODEL(1:PR-STRLEN)
                       MOVE PR-STRLEN TO PR-RESP-MODELLEN
                    END-IF
                 END-IF
              END-IF
           END-IF
           MOVE PR-SAVE3 TO PR-NODE
           MOVE "provider" TO PR-KEY
           MOVE 8 TO PR-KEYLEN
           PERFORM PR-LOOKUP-KEY
           IF PR-CHILD > 0
              CALL "JSON-TYPE" USING PR-CHILD PR-TYPE
              IF PR-TYPE = 7
                 CONTINUE
              ELSE
                 IF PR-TYPE NOT = 3
                    MOVE "invalid reply: provider is not text"
                      TO PR-ERR
                    MOVE 1 TO PR-FAIL
                    EXIT PARAGRAPH
                 END-IF
                 MOVE SPACES TO PR-STR
                 MOVE 0 TO PR-STRLEN
                 CALL "JSON-GET-STRING" USING PR-CHILD PR-STR
                   256 PR-STRLEN PR-JERR
                 IF FUNCTION TRIM(PR-JERR) NOT = SPACES
                    MOVE "invalid reply: provider is not text"
                      TO PR-ERR
                    MOVE 1 TO PR-FAIL
                    EXIT PARAGRAPH
                 END-IF
                 IF PR-STRLEN > 0
                    IF PR-RESP-PROVIDERLEN > 0
                       IF PR-RESP-PROVIDERLEN NOT = PR-STRLEN
                          MOVE "conflicting response provider"
                            TO PR-ERR
                          MOVE 1 TO PR-FAIL
                          EXIT PARAGRAPH
                       END-IF
                       IF PR-RESP-PROVIDER(1:PR-RESP-PROVIDERLEN)
                          NOT = PR-STR(1:PR-STRLEN)
                          MOVE "conflicting response provider"
                            TO PR-ERR
                          MOVE 1 TO PR-FAIL
                          EXIT PARAGRAPH
                       END-IF
                    ELSE
                       MOVE PR-STR(1:PR-STRLEN)
                         TO PR-RESP-PROVIDER(1:PR-STRLEN)
                       MOVE PR-STRLEN TO PR-RESP-PROVIDERLEN
                    END-IF
                 END-IF
              END-IF
           END-IF
           MOVE PR-SAVE3 TO PR-NODE
           EXIT.

       PR-ABSORB-USAGE.
           MOVE "usage" TO PR-KEY
           MOVE 5 TO PR-KEYLEN
           PERFORM PR-LOOKUP-KEY
           IF PR-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           MOVE PR-CHILD TO PR-SAVE1
           CALL "JSON-TYPE" USING PR-SAVE1 PR-TYPE
           IF PR-TYPE = 7
              EXIT PARAGRAPH
           END-IF
           IF PR-TYPE NOT = 1
              MOVE "ambiguous usage" TO PR-ERR
              MOVE 1 TO PR-FAIL
              EXIT PARAGRAPH
           END-IF
           IF PR-USAGE-SEEN = 1
              MOVE "ambiguous usage" TO PR-ERR
              MOVE 1 TO PR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO PR-USAGE-SEEN PR-CHUNK-USAGE
           MOVE PR-CHILD TO PR-NODE
           PERFORM PR-PARSE-USAGE
           EXIT.

       PR-BUILD-REQUEST.
           MOVE SPACES TO PR-REQ
           MOVE 0 TO PR-REQLEN
           MOVE 0 TO PR-BODYLEN
           MOVE SPACES TO PR-TMP
           STRING '{' DELIMITED BY SIZE INTO PR-TMP
           END-STRING
           PERFORM PR-APPEND-BODY-TMP
           IF PR-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF PR-MAX-TOKENS-PRESENT = 1
              MOVE SPACES TO PR-TMP
              MOVE PR-MAX-TOKENS TO PR-FMT-VAL
              PERFORM PR-FMT
              MOVE FUNCTION TRIM(PR-FMT-X) TO PR-FMT-X2
              MOVE 0 TO PR-N
              PERFORM VARYING PR-J FROM 1 BY 1 UNTIL PR-J > 18
                 IF PR-FMT-X2(PR-J:1) = SPACE
                    EXIT PERFORM
                 END-IF
                 ADD 1 TO PR-N
              END-PERFORM
              STRING '"max_tokens":' PR-FMT-X2(1:PR-N) ','
                DELIMITED BY SIZE INTO PR-TMP
              END-STRING
              PERFORM PR-APPEND-BODY-TMP
              IF PR-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
           END-IF
           MOVE SPACES TO PR-TMP
           STRING '"messages":[' DELIMITED BY SIZE INTO PR-TMP
           END-STRING
           PERFORM PR-APPEND-BODY-TMP
           IF PR-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-ARRAY-COUNT" USING PR-MESSAGES-NODE PR-MSG-COUNT
           PERFORM VARYING PR-MSG-IDX FROM 1 BY 1
              UNTIL PR-MSG-IDX > PR-MSG-COUNT OR PR-FAIL = 1
              CALL "JSON-ARRAY-AT" USING PR-MESSAGES-NODE PR-MSG-IDX
                PR-MSG-NODE
              CALL "JSON-RAW" USING PR-MSG-NODE PR-RAW PR-RAWMAX
                PR-RAWLEN PR-JERR
              IF PR-MSG-IDX > 1
                 IF PR-BODYLEN + 1 > PR-BODYMAX
                    PERFORM PR-REQ-OVERFLOW
                    EXIT PARAGRAPH
                 END-IF
                 STRING "," DELIMITED BY SIZE
                   INTO PR-BODY(PR-BODYLEN + 1:1)
                 END-STRING
                 ADD 1 TO PR-BODYLEN
              END-IF
              IF PR-BODYLEN + PR-RAWLEN > PR-BODYMAX
                 PERFORM PR-REQ-OVERFLOW
                 EXIT PARAGRAPH
              END-IF
              MOVE PR-RAW(1:PR-RAWLEN)
                TO PR-BODY(PR-BODYLEN + 1:PR-RAWLEN)
              ADD PR-RAWLEN TO PR-BODYLEN
           END-PERFORM
           IF PR-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO PR-TMP
           STRING ']' DELIMITED BY SIZE INTO PR-TMP
           END-STRING
           PERFORM PR-APPEND-BODY-TMP
           IF PR-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO PR-TMP
           STRING ',"model":"' DELIMITED BY SIZE INTO PR-TMP
           END-STRING
           PERFORM PR-APPEND-BODY-TMP
           IF PR-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE PR-MODEL(1:PR-MODELLEN) TO PR-ESC-IN(1:PR-MODELLEN)
           MOVE PR-MODELLEN TO PR-ESC-INLEN
           PERFORM PR-ESC-APPEND-BODY
           IF PR-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF PR-BODYLEN + 1 > PR-BODYMAX
              PERFORM PR-REQ-OVERFLOW
              EXIT PARAGRAPH
           END-IF
           STRING '"' DELIMITED BY SIZE
             INTO PR-BODY(PR-BODYLEN + 1:1)
           END-STRING
           ADD 1 TO PR-BODYLEN
           IF PR-EFFORT-PRESENT = 1
              MOVE SPACES TO PR-TMP
              STRING ',"reasoning_effort":"' DELIMITED BY SIZE
                INTO PR-TMP
              END-STRING
              PERFORM PR-APPEND-BODY-TMP
              IF PR-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
              MOVE PR-EFFORT(1:PR-EFFORTLEN)
                TO PR-ESC-IN(1:PR-EFFORTLEN)
              MOVE PR-EFFORTLEN TO PR-ESC-INLEN
              PERFORM PR-ESC-APPEND-BODY
              IF PR-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
              IF PR-BODYLEN + 1 > PR-BODYMAX
                 PERFORM PR-REQ-OVERFLOW
                 EXIT PARAGRAPH
              END-IF
              STRING '"' DELIMITED BY SIZE
                INTO PR-BODY(PR-BODYLEN + 1:1)
              END-STRING
              ADD 1 TO PR-BODYLEN
           END-IF
           IF PR-STREAM = 1
              MOVE SPACES TO PR-TMP
              STRING ',"stream":true,"stream_options":'
                DELIMITED BY SIZE INTO PR-TMP
              END-STRING
              PERFORM PR-APPEND-BODY-TMP
              IF PR-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
              MOVE SPACES TO PR-TMP
              STRING '{"include_usage":true}'
                DELIMITED BY SIZE INTO PR-TMP
              END-STRING
              PERFORM PR-APPEND-BODY-TMP
              IF PR-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
           ELSE
              MOVE SPACES TO PR-TMP
              STRING ',"stream":false' DELIMITED BY SIZE
                INTO PR-TMP
              END-STRING
              PERFORM PR-APPEND-BODY-TMP
              IF PR-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
           END-IF
           IF PR-TOOL-CHOICE-PRESENT = 1
              MOVE SPACES TO PR-TMP
              STRING ',"tool_choice":"' DELIMITED BY SIZE
                INTO PR-TMP
              END-STRING
              PERFORM PR-APPEND-BODY-TMP
              IF PR-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
              MOVE PR-TOOL-CHOICE(1:PR-TOOL-CHOICELEN)
                TO PR-ESC-IN(1:PR-TOOL-CHOICELEN)
              MOVE PR-TOOL-CHOICELEN TO PR-ESC-INLEN
              PERFORM PR-ESC-APPEND-BODY
              IF PR-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
              IF PR-BODYLEN + 1 > PR-BODYMAX
                 PERFORM PR-REQ-OVERFLOW
                 EXIT PARAGRAPH
              END-IF
              STRING '"' DELIMITED BY SIZE
                INTO PR-BODY(PR-BODYLEN + 1:1)
              END-STRING
              ADD 1 TO PR-BODYLEN
           END-IF
           IF PR-TOOLS-PRESENT = 1
              MOVE SPACES TO PR-TMP
              STRING ',"tools":' DELIMITED BY SIZE INTO PR-TMP
              END-STRING
              PERFORM PR-APPEND-BODY-TMP
              IF PR-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
              CALL "JSON-RAW" USING PR-TOOLS-NODE PR-RAW PR-RAWMAX
                PR-RAWLEN PR-JERR
              IF PR-BODYLEN + PR-RAWLEN > PR-BODYMAX
                 PERFORM PR-REQ-OVERFLOW
                 EXIT PARAGRAPH
              END-IF
              MOVE PR-RAW(1:PR-RAWLEN)
                TO PR-BODY(PR-BODYLEN + 1:PR-RAWLEN)
              ADD PR-RAWLEN TO PR-BODYLEN
           END-IF
           MOVE SPACES TO PR-TMP
           STRING '}' DELIMITED BY SIZE INTO PR-TMP
           END-STRING
           PERFORM PR-APPEND-BODY-TMP
           IF PR-FAIL = 1
              EXIT PARAGRAPH
           END-IF
      * Request line.
           MOVE SPACES TO PR-TMP
           STRING "POST " PR-PATH(1:PR-PATHLEN) " HTTP/1.1"
             DELIMITED BY SIZE INTO PR-TMP
           END-STRING
           PERFORM PR-APPEND-REQ-TMP
           IF PR-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO PR-TMP
           MOVE PR-PORT TO PR-FMT-VAL
           PERFORM PR-FMT
           MOVE FUNCTION TRIM(PR-FMT-X) TO PR-FMT-X2
           MOVE 0 TO PR-N
           PERFORM VARYING PR-J FROM 1 BY 1 UNTIL PR-J > 18
              IF PR-FMT-X2(PR-J:1) = SPACE
                 EXIT PERFORM
              END-IF
              ADD 1 TO PR-N
           END-PERFORM
           STRING "Host: " PR-HOST(1:PR-HOSTLEN) ":"
             PR-FMT-X2(1:PR-N) DELIMITED BY SIZE INTO PR-TMP
           END-STRING
           PERFORM PR-APPEND-REQ-TMP
           IF PR-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO PR-TMP
           STRING "Content-Type: application/json"
             DELIMITED BY SIZE INTO PR-TMP
           END-STRING
           PERFORM PR-APPEND-REQ-TMP
           IF PR-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO PR-TMP
           IF PR-STREAM = 1
              STRING "Accept: text/event-stream"
                DELIMITED BY SIZE INTO PR-TMP
              END-STRING
           ELSE
              STRING "Accept: application/json"
                DELIMITED BY SIZE INTO PR-TMP
              END-STRING
           END-IF
           PERFORM PR-APPEND-REQ-TMP
           IF PR-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO PR-TMP
           MOVE PR-BODYLEN TO PR-FMT-VAL
           PERFORM PR-FMT
           MOVE FUNCTION TRIM(PR-FMT-X) TO PR-FMT-X2
           MOVE 0 TO PR-N
           PERFORM VARYING PR-J FROM 1 BY 1 UNTIL PR-J > 18
              IF PR-FMT-X2(PR-J:1) = SPACE
                 EXIT PERFORM
              END-IF
              ADD 1 TO PR-N
           END-PERFORM
           STRING "Content-Length: " PR-FMT-X2(1:PR-N)
             DELIMITED BY SIZE INTO PR-TMP
           END-STRING
           PERFORM PR-APPEND-REQ-TMP
           IF PR-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO PR-TMP
           STRING "Connection: close" DELIMITED BY SIZE INTO PR-TMP
           END-STRING
           PERFORM PR-APPEND-REQ-TMP
           IF PR-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF PR-APIKEYLEN > 0
              MOVE SPACES TO PR-TMP
              STRING "Authorization: Bearer "
                PR-APIKEY(1:PR-APIKEYLEN)
                DELIMITED BY SIZE INTO PR-TMP
              END-STRING
              PERFORM PR-APPEND-REQ-TMP
              IF PR-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
           END-IF
           MOVE SPACES TO PR-TMP
           PERFORM PR-APPEND-REQ-TMP
           IF PR-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF PR-REQLEN + PR-BODYLEN > PR-REQMAX
              PERFORM PR-REQ-OVERFLOW
              EXIT PARAGRAPH
           END-IF
           MOVE PR-BODY(1:PR-BODYLEN)
             TO PR-REQ(PR-REQLEN + 1:PR-BODYLEN)
           ADD PR-BODYLEN TO PR-REQLEN
           EXIT.

       PR-APPEND-REQ-TMP.
           IF PR-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE PR-TMP TO PR-LENBUF
           MOVE 0 TO PR-LENBUF-LEN
           PERFORM VARYING PR-J FROM 4096 BY -1 UNTIL PR-J < 1
              IF PR-LENBUF(PR-J:1) NOT = SPACE
                 MOVE PR-J TO PR-LENBUF-LEN
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF PR-LENBUF-LEN > 0
              IF PR-REQLEN + PR-LENBUF-LEN > PR-REQMAX
                 PERFORM PR-REQ-OVERFLOW
                 EXIT PARAGRAPH
              END-IF
              MOVE PR-LENBUF(1:PR-LENBUF-LEN)
                TO PR-REQ(PR-REQLEN + 1:PR-LENBUF-LEN)
              ADD PR-LENBUF-LEN TO PR-REQLEN
           END-IF
           IF PR-REQLEN + 2 > PR-REQMAX
              PERFORM PR-REQ-OVERFLOW
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO PR-TMP
           MOVE X"0D0A" TO PR-TMP(1:2)
           MOVE PR-TMP TO PR-LENBUF
           MOVE 2 TO PR-LENBUF-LEN
           MOVE PR-LENBUF(1:2)
             TO PR-REQ(PR-REQLEN + 1:2)
           ADD 2 TO PR-REQLEN
           EXIT.

       PR-APPEND-BODY-TMP.
           IF PR-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE PR-TMP TO PR-LENBUF
           MOVE 0 TO PR-LENBUF-LEN
           PERFORM VARYING PR-J FROM 4096 BY -1 UNTIL PR-J < 1
              IF PR-LENBUF(PR-J:1) NOT = SPACE
                 MOVE PR-J TO PR-LENBUF-LEN
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF PR-LENBUF-LEN > 0
              IF PR-BODYLEN + PR-LENBUF-LEN > PR-BODYMAX
                 PERFORM PR-REQ-OVERFLOW
                 EXIT PARAGRAPH
              END-IF
              MOVE PR-LENBUF(1:PR-LENBUF-LEN)
                TO PR-BODY(PR-BODYLEN + 1:PR-LENBUF-LEN)
              ADD PR-LENBUF-LEN TO PR-BODYLEN
           END-IF
           EXIT.

       PR-ESC-APPEND-BODY.
           IF PR-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-ESCAPE" USING PR-ESC-IN PR-ESC-INLEN PR-ESC
             PR-ESCMAX PR-ESCLEN PR-JERR
           IF PR-ESCLEN > 0
              IF PR-BODYLEN + PR-ESCLEN > PR-BODYMAX
                 PERFORM PR-REQ-OVERFLOW
                 EXIT PARAGRAPH
              END-IF
              MOVE PR-ESC(1:PR-ESCLEN)
                TO PR-BODY(PR-BODYLEN + 1:PR-ESCLEN)
              ADD PR-ESCLEN TO PR-BODYLEN
           END-IF
           EXIT.

       PR-REQ-OVERFLOW.
           MOVE "resource_limit: request too large" TO PR-ERR
           MOVE 1 TO PR-FAIL
           EXIT.

       PR-SEND-REQUEST.
           CALL "sp_http_connect" USING PR-HOST PR-HOSTLEN PR-PORT
             PR-USE-TLS PR-TIMEOUT PR-CONN PR-NETERR
           IF PR-CONN < 0 OR PR-NETERR NOT = 0
              IF PR-NETERR = 9000
                 MOVE "stopped_by_owner: you stopped it" TO PR-ERR
              ELSE
                 IF PR-NETERR = 9001
                    MOVE "its lead is no longer running" TO PR-ERR
                 ELSE
                    MOVE PR-NETERR TO PR-FMT-VAL
                    PERFORM PR-FMT
                    MOVE SPACES TO PR-ERR
                    STRING "connection failed: error "
                      FUNCTION TRIM(PR-FMT-X)
                      DELIMITED BY SIZE INTO PR-ERR
                    END-STRING
                 END-IF
              END-IF
              PERFORM PR-SET-NOT-SENT-REPLY
              EXIT PARAGRAPH
           END-IF
           CALL "sp_http_write" USING PR-CONN PR-REQ PR-REQLEN
             PR-WRITTEN PR-NETERR
           IF PR-NETERR NOT = 0 OR PR-WRITTEN NOT = PR-REQLEN
              CALL "sp_http_close" USING PR-CONN
              IF PR-NETERR = 9000
                 MOVE "stopped_by_owner: you stopped it" TO PR-ERR
              ELSE
                 IF PR-NETERR = 9001
                    MOVE "its lead is no longer running" TO PR-ERR
                 ELSE
                    MOVE "request write failed" TO PR-ERR
                 END-IF
              END-IF
              MOVE 1 TO PR-TRANSPORT-ERROR PR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO PR-RAWLEN PR-EOF
           PERFORM UNTIL PR-EOF = 1 OR PR-FAIL = 1
              MOVE PR-READMAX TO PR-READN
              CALL "sp_http_read" USING PR-CONN PR-READBUF PR-READMAX
                PR-NETERR RETURNING PR-READN
              EVALUATE TRUE
                 WHEN PR-READN > 0
                    IF PR-RAWLEN + PR-READN > PR-RAWMAX
                       MOVE "response too large" TO PR-ERR
                       MOVE 1 TO PR-FAIL
                       EXIT PERFORM
                    END-IF
                    MOVE PR-READBUF(1:PR-READN)
                      TO PR-RAW(PR-RAWLEN + 1:PR-READN)
                    ADD PR-READN TO PR-RAWLEN
                 WHEN PR-READN = 0
                    MOVE 1 TO PR-EOF
                 WHEN OTHER
                    IF PR-NETERR = 9000
                       MOVE "stopped_by_owner: you stopped it"
                         TO PR-ERR
                    ELSE
                       IF PR-NETERR = 9001
                          MOVE "its lead is no longer running"
                            TO PR-ERR
                       ELSE
                          MOVE "response read failed" TO PR-ERR
                       END-IF
                    END-IF
                    MOVE 1 TO PR-TRANSPORT-ERROR PR-FAIL
                    EXIT PERFORM
              END-EVALUATE
           END-PERFORM
           CALL "sp_http_close" USING PR-CONN
           EXIT.

       PR-SET-NOT-SENT-REPLY.
           MOVE "not_sent" TO PR-REPLY-STATUS
           MOVE 8 TO PR-REPLY-STATUSLEN
           MOVE 0 TO PR-HTTP-PRESENT
           MOVE "verified_zero" TO PR-BILL-STATUS
           MOVE 13 TO PR-BILL-STATUSLEN
           MOVE SPACES TO PR-BILL-REASON
           MOVE "not_sent" TO PR-BILL-REASON
           PERFORM PR-TRIM-BILL-REASON
           MOVE 0 TO PR-COST-PRESENT PR-AGAIN-PRESENT
           MOVE PR-ERR TO PR-ERROR-STR
           PERFORM PR-TRIM-ERROR-STR
           MOVE 1 TO PR-NOT-SENT
           EXIT.

       PR-EMIT-TRANSPORT-ERROR.
           IF PR-CALL-MODE = 1
              MOVE 0 TO L-REQBODYLEN
           END-IF
           MOVE "no_reply" TO PR-REPLY-STATUS
           MOVE 8 TO PR-REPLY-STATUSLEN
           MOVE 0 TO PR-HTTP-PRESENT PR-AGAIN-PRESENT PR-COST-PRESENT
           MOVE 0 TO PR-NOT-SENT
           MOVE "unknown" TO PR-BILL-STATUS
           MOVE 7 TO PR-BILL-STATUSLEN
           MOVE SPACES TO PR-BILL-REASON
           MOVE "http_transport_error" TO PR-BILL-REASON
           PERFORM PR-TRIM-BILL-REASON
           MOVE PR-ERR TO PR-ERROR-STR
           PERFORM PR-TRIM-ERROR-STR
           PERFORM PR-EMIT-REPLY
           EXIT.

       PR-PARSE-RESPONSE.
           MOVE 0 TO PR-HDR-END
           PERFORM VARYING PR-I FROM 1 BY 1 UNTIL PR-I + 3 > PR-RAWLEN
              IF PR-RAW(PR-I:4) = X"0D0A0D0A"
                 MOVE PR-I TO PR-HDR-END
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF PR-HDR-END = 0
              MOVE "response has no header terminator" TO PR-ERR
              MOVE 1 TO PR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE PR-RAW(1:PR-HDR-END - 1) TO PR-HEADERS
           COMPUTE PR-HDRLEN = PR-HDR-END - 1
           PERFORM PR-PARSE-STATUS
           IF PR-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO PR-CHUNKED PR-CL-PRESENT PR-CONTENT-LENGTH
           MOVE 0 TO PR-RETRY-PRESENT PR-RETRY-AFTER
           MOVE 0 TO PR-RETRY-INVALID PR-SHOULD-RETRY-FALSE
           PERFORM PR-PARSE-HEADERS
           IF PR-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF PR-STATUS >= 300 AND PR-STATUS < 400
              MOVE "failed" TO PR-REPLY-STATUS
              MOVE 6 TO PR-REPLY-STATUSLEN
              MOVE PR-STATUS TO PR-HTTP-STATUS
              MOVE "redirect refused" TO PR-ERROR-STR
              MOVE 16 TO PR-ERROR-LEN
              MOVE 1 TO PR-ERROR-PRESENT
              PERFORM PR-SET-REFUSED-BILLING
              IF PR-CALL-MODE = 1
                 MOVE 0 TO L-REQBODYLEN
              END-IF
              EXIT PARAGRAPH
           END-IF
           IF PR-STATUS = 429 OR PR-STATUS = 503
              MOVE "busy" TO PR-REPLY-STATUS
              MOVE 4 TO PR-REPLY-STATUSLEN
              MOVE PR-STATUS TO PR-HTTP-STATUS
              PERFORM PR-SET-REFUSED-BILLING
              MOVE 0 TO PR-AGAIN-PRESENT PR-AGAIN-IN
              IF PR-SHOULD-RETRY-FALSE = 1
                 EXIT PARAGRAPH
              END-IF
              IF PR-RETRY-PRESENT = 1
                 IF PR-RETRY-INVALID = 1
                    EXIT PARAGRAPH
                 END-IF
                 MOVE PR-RETRY-AFTER TO PR-AGAIN-IN
                 MOVE 1 TO PR-AGAIN-PRESENT
              ELSE
                 MOVE 0 TO PR-AGAIN-IN
                 MOVE 1 TO PR-AGAIN-PRESENT
              END-IF
              EXIT PARAGRAPH
           END-IF
           IF PR-STATUS < 200 OR PR-STATUS >= 300
              MOVE "failed" TO PR-REPLY-STATUS
              MOVE 6 TO PR-REPLY-STATUSLEN
              MOVE PR-STATUS TO PR-HTTP-STATUS
              MOVE "provider returned an error status" TO PR-ERROR-STR
              MOVE 33 TO PR-ERROR-LEN
              MOVE 1 TO PR-ERROR-PRESENT
              PERFORM PR-SET-REFUSED-BILLING
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO PR-BODYLEN
           COMPUTE PR-J = PR-HDR-END + 4
           IF PR-CHUNKED = 1
              PERFORM PR-DECODE-CHUNKED
              IF PR-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
           END-IF
           IF PR-CHUNKED = 0 AND PR-CL-PRESENT = 1
              IF PR-CONTENT-LENGTH > PR-RAWMAX
                 MOVE "response too large" TO PR-ERR
                 MOVE 1 TO PR-FAIL
                 EXIT PARAGRAPH
              END-IF
              COMPUTE PR-N = PR-RAWLEN - PR-J + 1
              IF PR-N < PR-CONTENT-LENGTH
                 MOVE "the response ended prematurely" TO PR-ERR
                 MOVE 1 TO PR-FAIL
                 EXIT PARAGRAPH
              END-IF
              IF PR-N > PR-CONTENT-LENGTH
                 MOVE PR-CONTENT-LENGTH TO PR-N
              END-IF
              IF PR-N > 0
                 MOVE PR-RAW(PR-J:PR-N) TO PR-BODY(1:PR-N)
                 MOVE PR-N TO PR-BODYLEN
              END-IF
           END-IF
           IF PR-CHUNKED = 0 AND PR-CL-PRESENT = 0
              COMPUTE PR-N = PR-RAWLEN - PR-J + 1
              IF PR-N > 0
                 MOVE PR-RAW(PR-J:PR-N) TO PR-BODY(1:PR-N)
                 MOVE PR-N TO PR-BODYLEN
              END-IF
           END-IF
           IF PR-STREAM = 1
              PERFORM PR-PARSE-SSE
           ELSE
              PERFORM PR-PARSE-JSON-REPLY
           END-IF
           IF PR-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM PR-VALIDATE-RESPONSE
           IF PR-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM PR-SET-BILLING
           EXIT.

       PR-PARSE-STATUS.
           MOVE SPACES TO PR-LINE
           MOVE 0 TO PR-LINELEN
           PERFORM VARYING PR-I FROM 1 BY 1 UNTIL PR-I > PR-HDRLEN
              IF PR-HEADERS(PR-I:1) = X"0A"
                 EXIT PERFORM
              END-IF
              MOVE PR-HEADERS(PR-I:1) TO PR-CH
              IF PR-CH NOT = X"0D"
                 ADD 1 TO PR-LINELEN
                 MOVE PR-CH TO PR-LINE(PR-LINELEN:1)
              END-IF
           END-PERFORM
           IF PR-LINE(1:5) NOT = "HTTP/"
              MOVE "malformed HTTP status line" TO PR-ERR
              MOVE 1 TO PR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO PR-STATUS
           PERFORM VARYING PR-I FROM 1 BY 1 UNTIL PR-I > PR-LINELEN
              IF PR-LINE(PR-I:1) = SPACE AND PR-I > 5
                 ADD 1 TO PR-I
                 MOVE 0 TO PR-STATUS
                 PERFORM VARYING PR-J FROM 0 BY 1
                    UNTIL PR-J > 3 OR PR-J > PR-LINELEN - PR-I
                    MOVE PR-LINE(PR-I + PR-J:1) TO PR-CH
                    MOVE FUNCTION ORD(PR-CH) TO PR-ORD
                    SUBTRACT 1 FROM PR-ORD
                    IF PR-ORD < 48 OR PR-ORD > 57
                       EXIT PERFORM
                    END-IF
                    COMPUTE PR-STATUS = PR-STATUS * 10 + PR-ORD - 48
                 END-PERFORM
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF PR-STATUS < 100 OR PR-STATUS > 599
              MOVE "malformed HTTP status code" TO PR-ERR
              MOVE 1 TO PR-FAIL
           ELSE
              MOVE 1 TO PR-HTTP-PRESENT
           END-IF
           EXIT.

       PR-PARSE-HEADERS.
           MOVE 0 TO PR-I
           PERFORM UNTIL PR-I >= PR-HDRLEN OR PR-FAIL = 1
              MOVE 0 TO PR-LINELEN
              MOVE SPACES TO PR-LINE
              PERFORM UNTIL PR-I >= PR-HDRLEN
                 ADD 1 TO PR-I
                 MOVE PR-HEADERS(PR-I:1) TO PR-CH
                 IF PR-CH = X"0A"
                    EXIT PERFORM
                 END-IF
                 IF PR-CH NOT = X"0D"
                    ADD 1 TO PR-LINELEN
                    MOVE PR-CH TO PR-LINE(PR-LINELEN:1)
                 END-IF
              END-PERFORM
              IF PR-LINELEN > 0
                 PERFORM PR-HEADER-LINE
              END-IF
           END-PERFORM
           EXIT.

       PR-HEADER-LINE.
           MOVE 0 TO PR-K
           PERFORM VARYING PR-J FROM 1 BY 1 UNTIL PR-J > PR-LINELEN
              IF PR-LINE(PR-J:1) = ":"
                 MOVE PR-J TO PR-K
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF PR-K = 0
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO PR-STR
           MOVE 0 TO PR-STRLEN PR-VSTART
           COMPUTE PR-N = PR-K + 1
           PERFORM VARYING PR-J FROM PR-N BY 1
              UNTIL PR-J > PR-LINELEN
              IF PR-LINE(PR-J:1) NOT = SPACE AND
                 PR-LINE(PR-J:1) NOT = X"09"
                 MOVE PR-J TO PR-VSTART
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF PR-VSTART > 0
              PERFORM VARYING PR-J FROM PR-VSTART BY 1
                 UNTIL PR-J > PR-LINELEN
                 IF PR-STRLEN < 65536
                    ADD 1 TO PR-STRLEN
                    MOVE PR-LINE(PR-J:1) TO PR-STR(PR-STRLEN:1)
                 END-IF
              END-PERFORM
              PERFORM UNTIL PR-STRLEN = 0
                 IF PR-STR(PR-STRLEN:1) = SPACE OR
                    PR-STR(PR-STRLEN:1) = X"09"
                    SUBTRACT 1 FROM PR-STRLEN
                 ELSE
                    EXIT PERFORM
                 END-IF
              END-PERFORM
           END-IF
           MOVE SPACES TO PR-TMP
           COMPUTE PR-N = PR-K - 1
           IF PR-N > 0 AND PR-N <= 64
              MOVE FUNCTION LOWER-CASE(PR-LINE(1:PR-N))
                TO PR-TMP(1:PR-N)
           END-IF
           IF PR-TMP(1:PR-N) = "transfer-encoding"
              IF PR-STRLEN >= 7 AND
                 FUNCTION LOWER-CASE(PR-STR(1:7)) = "chunked"
                 MOVE 1 TO PR-CHUNKED
              END-IF
           END-IF
           IF PR-TMP(1:PR-N) = "content-length"
              MOVE 0 TO PR-CONTENT-LENGTH
              IF PR-STRLEN < 1
                 MOVE "malformed Content-Length" TO PR-ERR
                 MOVE 1 TO PR-FAIL
                 EXIT PARAGRAPH
              END-IF
              PERFORM VARYING PR-J FROM 1 BY 1 UNTIL PR-J > PR-STRLEN
                 MOVE PR-STR(PR-J:1) TO PR-CH
                 MOVE FUNCTION ORD(PR-CH) TO PR-ORD
                 SUBTRACT 1 FROM PR-ORD
                 IF PR-ORD < 48 OR PR-ORD > 57
                    MOVE "malformed Content-Length" TO PR-ERR
                    MOVE 1 TO PR-FAIL
                    EXIT PARAGRAPH
                 END-IF
                 IF PR-CONTENT-LENGTH > 922337203685477579
                    MOVE "malformed Content-Length" TO PR-ERR
                    MOVE 1 TO PR-FAIL
                    EXIT PARAGRAPH
                 END-IF
                 COMPUTE PR-CONTENT-LENGTH =
                    PR-CONTENT-LENGTH * 10 + PR-ORD - 48
              END-PERFORM
              MOVE 1 TO PR-CL-PRESENT
           END-IF
           IF PR-TMP(1:PR-N) = "x-should-retry"
              IF PR-STRLEN = 5 AND
                 FUNCTION LOWER-CASE(PR-STR(1:5)) = "false"
                 MOVE 1 TO PR-SHOULD-RETRY-FALSE
              END-IF
           END-IF
           IF PR-TMP(1:PR-N) = "retry-after"
              IF PR-RETRY-PRESENT = 0
                 MOVE 1 TO PR-RETRY-PRESENT
                 PERFORM PR-PARSE-RETRY-AFTER
              END-IF
           END-IF
           EXIT.

       PR-PARSE-RETRY-AFTER.
           MOVE 0 TO PR-RETRY-AFTER PR-RETRY-INVALID
           MOVE 0 TO PR-RA-INT PR-RA-DIGIT-SEEN PR-RA-DOT
           MOVE 0 TO PR-RA-FRAC-NONZERO PR-RA-DIGIT
           IF PR-STRLEN < 1
              MOVE 1 TO PR-RETRY-INVALID
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING PR-J FROM 1 BY 1 UNTIL PR-J > PR-STRLEN
              MOVE PR-STR(PR-J:1) TO PR-CH
              MOVE FUNCTION ORD(PR-CH) TO PR-ORD
              SUBTRACT 1 FROM PR-ORD
              IF PR-ORD >= 48 AND PR-ORD <= 57
                 MOVE 1 TO PR-RA-DIGIT-SEEN
                 COMPUTE PR-RA-DIGIT = PR-ORD - 48
                 IF PR-RA-DOT = 1
                    IF PR-RA-DIGIT > 0
                       MOVE 1 TO PR-RA-FRAC-NONZERO
                    END-IF
                 ELSE
                    IF PR-RA-INT < 31536000
                       COMPUTE PR-RA-INT =
                          PR-RA-INT * 10 + PR-RA-DIGIT
                       IF PR-RA-INT > 31536000
                          MOVE 31536000 TO PR-RA-INT
                       END-IF
                    END-IF
                 END-IF
              ELSE
                 IF PR-ORD = 46
                    IF PR-RA-DOT = 1
                       MOVE 1 TO PR-RETRY-INVALID
                       EXIT PARAGRAPH
                    END-IF
                    MOVE 1 TO PR-RA-DOT
                 ELSE
                    MOVE 1 TO PR-RETRY-INVALID
                    EXIT PARAGRAPH
                 END-IF
              END-IF
           END-PERFORM
           IF PR-RA-DIGIT-SEEN NOT = 1
              MOVE 1 TO PR-RETRY-INVALID
              EXIT PARAGRAPH
           END-IF
           IF PR-RA-FRAC-NONZERO = 1
              IF PR-RA-INT < 31536000
                 ADD 1 TO PR-RA-INT
              END-IF
           END-IF
           IF PR-RA-INT < 1
              MOVE 1 TO PR-RA-INT
           END-IF
           MOVE PR-RA-INT TO PR-RETRY-AFTER
           EXIT.

       PR-DECODE-CHUNKED.
           MOVE 0 TO PR-CHUNK-OFF PR-BODYLEN
           PERFORM UNTIL PR-FAIL = 1
              MOVE 0 TO PR-CHUNK-SIZE PR-HEX-OK
              MOVE 0 TO PR-I
              PERFORM UNTIL PR-FAIL = 1
                 IF PR-J > PR-RAWLEN
                    MOVE "truncated chunked response" TO PR-ERR
                    MOVE 1 TO PR-FAIL
                    EXIT PERFORM
                 END-IF
                 MOVE PR-RAW(PR-J:1) TO PR-HEX-CH
                 MOVE FUNCTION ORD(PR-HEX-CH) TO PR-HEX-ORD
                 SUBTRACT 1 FROM PR-HEX-ORD
                 IF PR-HEX-ORD = 13
                    ADD 1 TO PR-J
                    IF PR-J <= PR-RAWLEN AND
                       PR-RAW(PR-J:1) = X"0A"
                       ADD 1 TO PR-J
                    END-IF
                    EXIT PERFORM
                 END-IF
                 IF PR-HEX-ORD = 10
                    ADD 1 TO PR-J
                    EXIT PERFORM
                 END-IF
                 EVALUATE TRUE
                    WHEN PR-HEX-ORD >= 48 AND PR-HEX-ORD <= 57
                       COMPUTE PR-VAL = PR-HEX-ORD - 48
                       MOVE 1 TO PR-HEX-OK
                    WHEN PR-HEX-ORD >= 65 AND PR-HEX-ORD <= 70
                       COMPUTE PR-VAL = PR-HEX-ORD - 55
                       MOVE 1 TO PR-HEX-OK
                    WHEN PR-HEX-ORD >= 97 AND PR-HEX-ORD <= 102
                       COMPUTE PR-VAL = PR-HEX-ORD - 87
                       MOVE 1 TO PR-HEX-OK
                    WHEN OTHER
                       MOVE 0 TO PR-HEX-OK
                 END-EVALUATE
                 IF PR-HEX-OK = 0
                    EXIT PERFORM
                 END-IF
                 COMPUTE PR-CHUNK-SIZE =
                    PR-CHUNK-SIZE * 16 + PR-VAL
                 ADD 1 TO PR-J
                 MOVE 1 TO PR-I
              END-PERFORM
              IF PR-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
              IF PR-I = 0
                 MOVE "malformed chunk size" TO PR-ERR
                 MOVE 1 TO PR-FAIL
                 EXIT PARAGRAPH
              END-IF
              IF PR-CHUNK-SIZE = 0
                 EXIT PARAGRAPH
              END-IF
              IF PR-BODYLEN + PR-CHUNK-SIZE > PR-RAWMAX OR
                 PR-J + PR-CHUNK-SIZE - 1 > PR-RAWLEN
                 MOVE "truncated or oversized chunk" TO PR-ERR
                 MOVE 1 TO PR-FAIL
                 EXIT PARAGRAPH
              END-IF
              MOVE PR-RAW(PR-J:PR-CHUNK-SIZE)
                TO PR-BODY(PR-BODYLEN + 1:PR-CHUNK-SIZE)
              ADD PR-CHUNK-SIZE TO PR-BODYLEN
              ADD PR-CHUNK-SIZE TO PR-J
              IF PR-J <= PR-RAWLEN AND PR-RAW(PR-J:1) = X"0D"
                 ADD 1 TO PR-J
              END-IF
              IF PR-J <= PR-RAWLEN AND PR-RAW(PR-J:1) = X"0A"
                 ADD 1 TO PR-J
              END-IF
           END-PERFORM
           EXIT.

       PR-PARSE-SSE.
           MOVE 0 TO PR-SSE-DONE
           MOVE 1 TO PR-I
           PERFORM UNTIL PR-I > PR-BODYLEN OR PR-SSE-DONE = 1
                    OR PR-FAIL = 1
              MOVE 0 TO PR-LINELEN
              MOVE SPACES TO PR-LINE
              PERFORM UNTIL PR-I > PR-BODYLEN
                 MOVE PR-BODY(PR-I:1) TO PR-CH
                 ADD 1 TO PR-I
                 IF PR-CH = X"0A"
                    EXIT PERFORM
                 END-IF
                 IF PR-CH NOT = X"0D"
                    ADD 1 TO PR-LINELEN
                    MOVE PR-CH TO PR-LINE(PR-LINELEN:1)
                 END-IF
              END-PERFORM
              IF PR-LINELEN >= 5 AND PR-LINE(1:5) = "data:"
                 MOVE 0 TO PR-DATA-START
                 PERFORM VARYING PR-J FROM 6 BY 1
                    UNTIL PR-J > PR-LINELEN
                    IF PR-LINE(PR-J:1) NOT = SPACE
                       MOVE PR-J TO PR-DATA-START
                       EXIT PERFORM
                    END-IF
                 END-PERFORM
                 IF PR-DATA-START > 0
                    COMPUTE PR-DATA-LEN =
                       PR-LINELEN - PR-DATA-START + 1
                    IF PR-DATA-LEN = 6 AND
                       PR-LINE(PR-DATA-START:6) = "[DONE]"
                       MOVE 1 TO PR-SSE-DONE
                       EXIT PERFORM
                    END-IF
                    MOVE PR-LINE(PR-DATA-START:PR-DATA-LEN)
                      TO PR-RAW(1:PR-DATA-LEN)
                    PERFORM PR-PARSE-CHUNK
                 END-IF
              END-IF
           END-PERFORM
           IF PR-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF PR-SSE-DONE NOT = 1
              MOVE "the response ended prematurely" TO PR-ERR
              MOVE 1 TO PR-FAIL
           END-IF
           EXIT.

       PR-PARSE-CHUNK.
           MOVE 0 TO PR-CHUNK-USAGE
           CALL "JSON-PARSE" USING PR-RAW PR-DATA-LEN PR-NODE
             PR-JERR PR-JERRPOS
           IF PR-NODE = 0
              MOVE "invalid provider response JSON" TO PR-ERR
              MOVE 1 TO PR-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING PR-NODE PR-TYPE
           IF PR-TYPE NOT = 1
              MOVE "invalid provider response JSON" TO PR-ERR
              MOVE 1 TO PR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE PR-NODE TO PR-SAVE2
           PERFORM PR-ABSORB-IDENTITY
           IF PR-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE PR-SAVE2 TO PR-NODE
           MOVE "error" TO PR-KEY MOVE 5 TO PR-KEYLEN
           PERFORM PR-LOOKUP-KEY
           IF PR-CHILD > 0
              MOVE PR-CHILD TO PR-SAVE1
              CALL "JSON-TYPE" USING PR-SAVE1 PR-TYPE
              IF PR-TYPE = 1
                 MOVE PR-SAVE1 TO PR-NODE
                 MOVE "message" TO PR-KEY MOVE 7 TO PR-KEYLEN
                 PERFORM PR-GET-STR-KEY
                 IF PR-CHILD > 0 AND PR-STRLEN > 0
                    MOVE PR-STR(1:PR-STRLEN)
                      TO PR-ERROR-STR(1:PR-STRLEN)
                    MOVE PR-STRLEN TO PR-ERROR-LEN
                    MOVE 1 TO PR-ERROR-PRESENT
                 END-IF
              END-IF
           END-IF
           MOVE PR-SAVE2 TO PR-NODE
           PERFORM PR-ABSORB-USAGE
           IF PR-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE PR-SAVE2 TO PR-NODE
           MOVE "choices" TO PR-KEY MOVE 7 TO PR-KEYLEN
           PERFORM PR-LOOKUP-KEY
           IF PR-CHILD = 0
              IF PR-ERROR-PRESENT = 1 OR PR-CHUNK-USAGE = 1
                 EXIT PARAGRAPH
              END-IF
              MOVE "missing assistant message: missing choices"
                TO PR-ERR
              MOVE 1 TO PR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE PR-CHILD TO PR-SAVE1
           CALL "JSON-TYPE" USING PR-SAVE1 PR-TYPE
           IF PR-TYPE NOT = 2
              IF PR-ERROR-PRESENT = 1
                 EXIT PARAGRAPH
              END-IF
              MOVE "missing assistant message: invalid choices"
                TO PR-ERR
              MOVE 1 TO PR-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-ARRAY-COUNT" USING PR-SAVE1 PR-N
           IF PR-N < 1
              IF PR-CHUNK-USAGE = 1 OR PR-ERROR-PRESENT = 1
                 EXIT PARAGRAPH
              END-IF
              MOVE "missing assistant message: empty choices"
                TO PR-ERR
              MOVE 1 TO PR-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-ARRAY-AT" USING PR-SAVE1 1 PR-ITEM-NODE
           IF PR-ITEM-NODE = 0
              MOVE "missing assistant message" TO PR-ERR
              MOVE 1 TO PR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE PR-ITEM-NODE TO PR-NODE
           PERFORM PR-PARSE-FINISH-REASON
           MOVE PR-ITEM-NODE TO PR-NODE
           MOVE "delta" TO PR-KEY MOVE 5 TO PR-KEYLEN
           PERFORM PR-LOOKUP-KEY
           IF PR-CHILD = 0
              MOVE PR-ITEM-NODE TO PR-NODE
              MOVE "message" TO PR-KEY MOVE 7 TO PR-KEYLEN
              PERFORM PR-LOOKUP-KEY
           END-IF
           IF PR-CHILD = 0
              MOVE "missing assistant message: missing delta"
                TO PR-ERR
              MOVE 1 TO PR-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING PR-CHILD PR-TYPE
           IF PR-TYPE NOT = 1
              MOVE "missing assistant message: invalid delta"
                TO PR-ERR
              MOVE 1 TO PR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE PR-CHILD TO PR-NODE
           MOVE "content" TO PR-KEY MOVE 7 TO PR-KEYLEN
           PERFORM PR-GET-STR-KEY
           IF PR-CHILD > 0 AND PR-JERR = SPACES AND PR-STRLEN > 0
              IF PR-TEXTLEN + PR-STRLEN > 1048576
                 MOVE "resource_limit: response text too large"
                   TO PR-ERR
                 MOVE 1 TO PR-FAIL
                 EXIT PARAGRAPH
              END-IF
              MOVE PR-STR(1:PR-STRLEN)
                TO PR-TEXT(PR-TEXTLEN + 1:PR-STRLEN)
              ADD PR-STRLEN TO PR-TEXTLEN
           END-IF
           EXIT.

       PR-PARSE-FINISH-REASON.
           MOVE "finish_reason" TO PR-KEY MOVE 13 TO PR-KEYLEN
           PERFORM PR-LOOKUP-KEY
           IF PR-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING PR-CHILD PR-TYPE
           IF PR-TYPE = 7
              EXIT PARAGRAPH
           END-IF
           IF PR-TYPE NOT = 3
              MOVE "invalid reply: finish_reason is not text"
                TO PR-ERR
              MOVE 1 TO PR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO PR-STR
           MOVE 0 TO PR-STRLEN
           CALL "JSON-GET-STRING" USING PR-CHILD PR-STR
             256 PR-STRLEN PR-JERR
           IF FUNCTION TRIM(PR-JERR) NOT = SPACES
              MOVE "invalid reply: finish_reason is not text"
                TO PR-ERR
              MOVE 1 TO PR-FAIL
              EXIT PARAGRAPH
           END-IF
           IF PR-STRLEN = 0
              EXIT PARAGRAPH
           END-IF
           IF PR-FINISH-PRESENT = 1
              IF NOT ((PR-FINISH-REASONLEN = 4 AND
                       PR-FINISH-REASON(1:4) = "stop") OR
                      (PR-FINISH-REASONLEN = 10 AND
                       PR-FINISH-REASON(1:10) = "tool_calls"))
                 EXIT PARAGRAPH
              END-IF
           END-IF
           MOVE SPACES TO PR-FINISH-REASON
           MOVE PR-STR(1:PR-STRLEN) TO PR-FINISH-REASON
           MOVE PR-STRLEN TO PR-FINISH-REASONLEN
           MOVE 1 TO PR-FINISH-PRESENT
           EXIT.

       PR-PARSE-JSON-REPLY.
           CALL "JSON-PARSE" USING PR-BODY PR-BODYLEN PR-NODE
             PR-JERR PR-JERRPOS
           IF PR-NODE = 0
              MOVE "invalid provider response JSON" TO PR-ERR
              MOVE 1 TO PR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE PR-NODE TO PR-SAVE2
           PERFORM PR-ABSORB-IDENTITY
           IF PR-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE PR-SAVE2 TO PR-NODE
           MOVE "error" TO PR-KEY MOVE 5 TO PR-KEYLEN
           PERFORM PR-LOOKUP-KEY
           IF PR-CHILD > 0
              MOVE PR-CHILD TO PR-SAVE1
              CALL "JSON-TYPE" USING PR-SAVE1 PR-TYPE
              IF PR-TYPE = 1
                 MOVE PR-SAVE1 TO PR-NODE
                 MOVE "message" TO PR-KEY MOVE 7 TO PR-KEYLEN
                 PERFORM PR-GET-STR-KEY
                 IF PR-CHILD > 0 AND PR-STRLEN > 0
                    MOVE PR-STR(1:PR-STRLEN)
                      TO PR-ERROR-STR(1:PR-STRLEN)
                    MOVE PR-STRLEN TO PR-ERROR-LEN
                    MOVE 1 TO PR-ERROR-PRESENT
                 END-IF
              END-IF
           END-IF
           MOVE PR-SAVE2 TO PR-NODE
           PERFORM PR-ABSORB-USAGE
           IF PR-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE PR-SAVE2 TO PR-NODE
           MOVE "choices" TO PR-KEY MOVE 7 TO PR-KEYLEN
           PERFORM PR-LOOKUP-KEY
           IF PR-CHILD = 0
              IF PR-ERROR-PRESENT = 1
                 EXIT PARAGRAPH
              END-IF
              MOVE "missing assistant message: missing choices"
                TO PR-ERR
              MOVE 1 TO PR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE PR-CHILD TO PR-SAVE1
           CALL "JSON-TYPE" USING PR-SAVE1 PR-TYPE
           IF PR-TYPE NOT = 2
              IF PR-ERROR-PRESENT = 1
                 EXIT PARAGRAPH
              END-IF
              MOVE "missing assistant message: invalid choices"
                TO PR-ERR
              MOVE 1 TO PR-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-ARRAY-COUNT" USING PR-SAVE1 PR-N
           IF PR-N < 1
              IF PR-ERROR-PRESENT = 1
                 EXIT PARAGRAPH
              END-IF
              MOVE "missing assistant message: empty choices"
                TO PR-ERR
              MOVE 1 TO PR-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-ARRAY-AT" USING PR-SAVE1 1 PR-ITEM-NODE
           IF PR-ITEM-NODE = 0
              MOVE "missing assistant message" TO PR-ERR
              MOVE 1 TO PR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE PR-ITEM-NODE TO PR-NODE
           MOVE "message" TO PR-KEY MOVE 7 TO PR-KEYLEN
           PERFORM PR-LOOKUP-KEY
           IF PR-CHILD = 0
              MOVE "missing assistant message" TO PR-ERR
              MOVE 1 TO PR-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING PR-CHILD PR-TYPE
           IF PR-TYPE NOT = 1
              MOVE "missing assistant message: invalid message"
                TO PR-ERR
              MOVE 1 TO PR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE PR-CHILD TO PR-SAVE1
           MOVE PR-CHILD TO PR-NODE
           MOVE "content" TO PR-KEY MOVE 7 TO PR-KEYLEN
           PERFORM PR-GET-STR-KEY
           IF PR-CHILD > 0 AND PR-JERR = SPACES
              IF PR-TEXTLEN + PR-STRLEN > 1048576
                 MOVE "resource_limit: response text too large"
                   TO PR-ERR
                 MOVE 1 TO PR-FAIL
                 EXIT PARAGRAPH
              END-IF
              MOVE PR-STR(1:PR-STRLEN)
                TO PR-TEXT(PR-TEXTLEN + 1:PR-STRLEN)
              ADD PR-STRLEN TO PR-TEXTLEN
           END-IF
           MOVE PR-SAVE1 TO PR-NODE
           MOVE "tool_calls" TO PR-KEY MOVE 10 TO PR-KEYLEN
           PERFORM PR-LOOKUP-KEY
           IF PR-CHILD > 0
              CALL "JSON-TYPE" USING PR-CHILD PR-TYPE
              IF PR-TYPE = 2
                 CALL "JSON-RAW" USING PR-CHILD PR-RAW PR-RAWMAX
                   PR-RAWLEN PR-JERR
                 IF PR-RAWLEN > 1048576
                    MOVE "resource_limit: tool call data too large"
                      TO PR-ERR
                    MOVE 1 TO PR-FAIL
                    EXIT PARAGRAPH
                 END-IF
                 IF PR-RAWLEN > 0
                    MOVE PR-RAW(1:PR-RAWLEN)
                      TO PR-TOOLCALLS-JSON(1:PR-RAWLEN)
                 END-IF
                 MOVE PR-RAWLEN TO PR-TOOLCALLS-LEN
              END-IF
           END-IF
           MOVE PR-ITEM-NODE TO PR-NODE
           PERFORM PR-PARSE-FINISH-REASON
           EXIT.

       PR-PARSE-USAGE.
           MOVE 0 TO PR-PROMPT-PRESENT PR-COMPLETION-PRESENT
           MOVE 0 TO PR-CACHED-PRESENT PR-CACHED-INVALID
           MOVE 0 TO PR-REASONING-PRESENT PR-REASONING-INVALID
           MOVE 0 TO PR-PROMPT PR-COMPLETION PR-CACHED
           MOVE 0 TO PR-REASONING
           MOVE 0 TO PR-COST-PRESENT PR-COST-INVALID
           MOVE 0 TO PR-COST-PICOS
           MOVE "prompt_tokens" TO PR-KEY MOVE 13 TO PR-KEYLEN
           PERFORM PR-GET-INT-KEY
           IF PR-CHILD > 0 AND PR-OK = 1
              MOVE PR-VAL TO PR-PROMPT
              MOVE 1 TO PR-PROMPT-PRESENT
           END-IF
           MOVE "completion_tokens" TO PR-KEY MOVE 17 TO PR-KEYLEN
           PERFORM PR-GET-INT-KEY
           IF PR-CHILD > 0 AND PR-OK = 1
              MOVE PR-VAL TO PR-COMPLETION
              MOVE 1 TO PR-COMPLETION-PRESENT
           END-IF
           MOVE "prompt_tokens_details" TO PR-KEY MOVE 21 TO PR-KEYLEN
           PERFORM PR-LOOKUP-KEY
           IF PR-CHILD > 0
              CALL "JSON-TYPE" USING PR-CHILD PR-TYPE
              IF PR-TYPE = 1
                 MOVE PR-CHILD TO PR-NODE
                 MOVE "cached_tokens" TO PR-KEY MOVE 13 TO PR-KEYLEN
                 PERFORM PR-GET-INT-KEY
                 IF PR-CHILD > 0
                    IF PR-OK = 1 AND PR-VAL >= 0
                       MOVE PR-VAL TO PR-CACHED
                       MOVE 1 TO PR-CACHED-PRESENT
                    ELSE
                       MOVE 1 TO PR-CACHED-INVALID
                    END-IF
                 END-IF
              ELSE
                 MOVE 1 TO PR-CACHED-INVALID
              END-IF
           END-IF
           MOVE PR-SAVE1 TO PR-NODE
           MOVE "completion_tokens_details" TO PR-KEY
           MOVE 25 TO PR-KEYLEN
           PERFORM PR-LOOKUP-KEY
           IF PR-CHILD > 0
              CALL "JSON-TYPE" USING PR-CHILD PR-TYPE
              IF PR-TYPE = 1
                 MOVE PR-CHILD TO PR-NODE
                 MOVE "reasoning_tokens" TO PR-KEY
                 MOVE 16 TO PR-KEYLEN
                 PERFORM PR-GET-INT-KEY
                 IF PR-CHILD > 0
                    IF PR-OK = 1 AND PR-VAL >= 0
                       MOVE PR-VAL TO PR-REASONING
                       MOVE 1 TO PR-REASONING-PRESENT
                    ELSE
                       MOVE 1 TO PR-REASONING-INVALID
                    END-IF
                 END-IF
              ELSE
                 MOVE 1 TO PR-REASONING-INVALID
              END-IF
           END-IF
           MOVE PR-SAVE1 TO PR-NODE
           MOVE "cost" TO PR-KEY MOVE 4 TO PR-KEYLEN
           PERFORM PR-LOOKUP-KEY
           IF PR-CHILD > 0
              CALL "JSON-TYPE" USING PR-CHILD PR-TYPE
              IF PR-TYPE = 7
                 CONTINUE
              ELSE
                 IF PR-TYPE = 4 OR PR-TYPE = 3
                    CALL "JSON-RAW" USING PR-CHILD PR-RAW PR-RAWMAX
                      PR-RAWLEN PR-JERR
                    IF PR-RAWLEN > 0 AND PR-RAWLEN <= 128
                       MOVE SPACES TO PR-COST-RAW
                       MOVE PR-RAW(1:PR-RAWLEN) TO PR-COST-RAW
                       MOVE PR-RAWLEN TO PR-COST-RAWLEN
                       PERFORM PR-PARSE-COST
                    ELSE
                       MOVE 1 TO PR-COST-INVALID
                    END-IF
                 ELSE
                    MOVE 1 TO PR-COST-INVALID
                 END-IF
              END-IF
           END-IF
           EXIT.

       PR-PARSE-COST.
           MOVE 0 TO PR-COST-PICOS PR-COST-PRESENT
           MOVE 1 TO PR-COST-INVALID
           MOVE 0 TO PR-COST-DOT PR-COST-NEG PR-COST-EXP
           MOVE 0 TO PR-COST-DIGIT-SEEN
           MOVE 0 TO PR-COST-OK PR-COST-SCALE
           IF PR-COST-RAWLEN < 1
              EXIT PARAGRAPH
           END-IF
           IF PR-COST-RAW(1:1) = '"'
              IF PR-COST-RAWLEN < 3
                 EXIT PARAGRAPH
              END-IF
              IF PR-COST-RAW(PR-COST-RAWLEN:1) NOT = '"'
                 EXIT PARAGRAPH
              END-IF
              MOVE PR-COST-RAW(2:PR-COST-RAWLEN - 2)
                TO PR-STR
              COMPUTE PR-STRLEN = PR-COST-RAWLEN - 2
           ELSE
              MOVE PR-COST-RAW(1:PR-COST-RAWLEN) TO PR-STR
              MOVE PR-COST-RAWLEN TO PR-STRLEN
           END-IF
           IF PR-STRLEN < 1
              EXIT PARAGRAPH
           END-IF
           IF PR-STR(1:1) = "-"
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO PR-K
           IF PR-STR(1:1) = "+"
              MOVE 2 TO PR-K
           END-IF
           MOVE 1 TO PR-COST-OK
           MOVE 0 TO PR-COST-SCALE
           PERFORM VARYING PR-J FROM PR-K BY 1
              UNTIL PR-J > PR-STRLEN
              MOVE PR-STR(PR-J:1) TO PR-CH
              MOVE FUNCTION ORD(PR-CH) TO PR-ORD
              SUBTRACT 1 FROM PR-ORD
              IF PR-ORD >= 48 AND PR-ORD <= 57
                 MOVE 1 TO PR-COST-DIGIT-SEEN
                 COMPUTE PR-COST-DIGIT = PR-ORD - 48
                 IF PR-COST-DOT = 1
                    IF PR-COST-SCALE < 12
                       ADD 1 TO PR-COST-SCALE
                       IF PR-COST-OK = 1
                          COMPUTE PR-COST-PICOS =
                             PR-COST-PICOS * 10 + PR-COST-DIGIT
                             ON SIZE ERROR MOVE 0 TO PR-COST-OK
                          END-COMPUTE
                       END-IF
                    ELSE
                       IF PR-COST-DIGIT NOT = 0
                          MOVE 0 TO PR-COST-OK
                       END-IF
                    END-IF
                 ELSE
                    IF PR-COST-OK = 1
                       COMPUTE PR-COST-PICOS =
                          PR-COST-PICOS * 10 + PR-COST-DIGIT
                          ON SIZE ERROR MOVE 0 TO PR-COST-OK
                       END-COMPUTE
                    END-IF
                 END-IF
                 IF PR-COST-OK = 0
                    EXIT PERFORM
                 END-IF
              ELSE
                 IF PR-ORD = 46
                    IF PR-COST-DOT = 1
                       MOVE 0 TO PR-COST-OK
                       EXIT PERFORM
                    END-IF
                    MOVE 1 TO PR-COST-DOT
                 ELSE
                    MOVE 0 TO PR-COST-OK
                    EXIT PERFORM
                 END-IF
              END-IF
           END-PERFORM
           IF PR-COST-OK NOT = 1 OR PR-COST-DIGIT-SEEN NOT = 1
              EXIT PARAGRAPH
           END-IF
      * Shift decimal digits to pico-dollars (12 fractional digits).
           COMPUTE PR-N = 12 - PR-COST-SCALE
           IF PR-N > 0
              PERFORM PR-N TIMES
                 IF PR-COST-OK = 1
                    COMPUTE PR-COST-PICOS = PR-COST-PICOS * 10
                       ON SIZE ERROR MOVE 0 TO PR-COST-OK
                    END-COMPUTE
                 END-IF
              END-PERFORM
           END-IF
           IF PR-COST-OK NOT = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO PR-COST-INVALID
           MOVE 1 TO PR-COST-PRESENT
           EXIT.

       PR-VALIDATE-RESPONSE.
           IF PR-RESP-MODELLEN = 0
              MOVE "provider model mismatch" TO PR-ERR
              MOVE 1 TO PR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO PR-MATCH
           IF PR-ONLY-ASLEN > 0
              IF PR-RESP-MODELLEN = PR-ONLY-ASLEN AND
                 PR-RESP-MODEL(1:PR-RESP-MODELLEN) =
                 PR-ONLY-AS(1:PR-ONLY-ASLEN)
                 MOVE 1 TO PR-MATCH
              END-IF
           ELSE
              IF PR-RESP-MODELLEN = PR-MODELLEN AND
                 PR-RESP-MODEL(1:PR-RESP-MODELLEN) =
                 PR-MODEL(1:PR-MODELLEN)
                 MOVE 1 TO PR-MATCH
              ELSE
                 PERFORM PR-DATED-MODEL-MATCH
              END-IF
           END-IF
           IF PR-MATCH NOT = 1
              MOVE "provider model mismatch" TO PR-ERR
              MOVE 1 TO PR-FAIL
              EXIT PARAGRAPH
           END-IF
           IF PR-ONLY-FROMLEN > 0
              IF PR-RESP-PROVIDERLEN = 0 OR
                 PR-RESP-PROVIDERLEN NOT = PR-ONLY-FROMLEN
                 MOVE "provider identity mismatch" TO PR-ERR
                 MOVE 1 TO PR-FAIL
                 EXIT PARAGRAPH
              END-IF
              MOVE PR-RESP-PROVIDER(1:PR-RESP-PROVIDERLEN)
                TO PR-STR
              MOVE FUNCTION LOWER-CASE(PR-STR(1:PR-RESP-PROVIDERLEN))
                TO PR-TMP
              MOVE PR-ONLY-FROM(1:PR-ONLY-FROMLEN) TO PR-STR2
              MOVE FUNCTION LOWER-CASE(PR-STR2(1:PR-ONLY-FROMLEN))
                TO PR-STR
              IF PR-TMP(1:PR-RESP-PROVIDERLEN) NOT =
                 PR-STR(1:PR-ONLY-FROMLEN)
                 MOVE "provider identity mismatch" TO PR-ERR
                 MOVE 1 TO PR-FAIL
                 EXIT PARAGRAPH
              END-IF
           END-IF
           IF PR-ERROR-PRESENT = 1 AND PR-ERROR-LEN > 0
              MOVE "failed" TO PR-REPLY-STATUS
              MOVE 6 TO PR-REPLY-STATUSLEN
              EXIT PARAGRAPH
           END-IF
           IF PR-FINISH-PRESENT = 1
              IF NOT ((PR-FINISH-REASONLEN = 4 AND
                       PR-FINISH-REASON(1:4) = "stop") OR
                      (PR-FINISH-REASONLEN = 10 AND
                       PR-FINISH-REASON(1:10) = "tool_calls"))
                 MOVE "failed" TO PR-REPLY-STATUS
                 MOVE 6 TO PR-REPLY-STATUSLEN
                 MOVE SPACES TO PR-ERROR-STR
                 IF PR-FINISH-REASONLEN > 0
                    STRING "the response was truncated: "
                      PR-FINISH-REASON(1:PR-FINISH-REASONLEN)
                      DELIMITED BY SIZE INTO PR-ERROR-STR
                    END-STRING
                 ELSE
                    MOVE "the response was truncated: "
                      TO PR-ERROR-STR
                 END-IF
                 PERFORM PR-TRIM-ERROR-STR
                 EXIT PARAGRAPH
              END-IF
           END-IF
      * An empty answer with no tool calls is not a completed turn.
           MOVE 0 TO PR-N
           PERFORM VARYING PR-I FROM 1 BY 1
              UNTIL PR-I > PR-TEXTLEN OR PR-N = 1
              MOVE PR-TEXT(PR-I:1) TO PR-CH
              MOVE FUNCTION ORD(PR-CH) TO PR-ORD
              SUBTRACT 1 FROM PR-ORD
              IF PR-ORD NOT = 32 AND PR-ORD NOT = 9 AND
                 PR-ORD NOT = 10 AND PR-ORD NOT = 13
                 MOVE 1 TO PR-N
              END-IF
           END-PERFORM
           IF PR-N = 0 AND
              (PR-TOOLCALLS-LEN < 1 OR
               (PR-TOOLCALLS-LEN = 2 AND
                PR-TOOLCALLS-JSON(1:2) = "[]"))
              MOVE "failed" TO PR-REPLY-STATUS
              MOVE 6 TO PR-REPLY-STATUSLEN
              MOVE "the response was empty" TO PR-ERROR-STR
              PERFORM PR-TRIM-ERROR-STR
              EXIT PARAGRAPH
           END-IF
           MOVE "completed" TO PR-REPLY-STATUS
           MOVE 9 TO PR-REPLY-STATUSLEN
           EXIT.

       PR-DATED-MODEL-MATCH.
           IF PR-RESP-MODELLEN NOT = PR-MODELLEN + 9
              EXIT PARAGRAPH
           END-IF
           IF PR-RESP-MODEL(1:PR-MODELLEN) NOT =
              PR-MODEL(1:PR-MODELLEN)
              EXIT PARAGRAPH
           END-IF
           IF PR-RESP-MODEL(PR-MODELLEN + 1:1) NOT = "-"
              EXIT PARAGRAPH
           END-IF
           PERFORM PR-IS-OPENROUTER-HOST
           IF PR-OK NOT = 1
              EXIT PARAGRAPH
           END-IF
           COMPUTE PR-N = PR-MODELLEN + 2
           PERFORM VARYING PR-I FROM PR-N BY 1
              UNTIL PR-I > PR-RESP-MODELLEN
              MOVE PR-RESP-MODEL(PR-I:1) TO PR-CH
              MOVE FUNCTION ORD(PR-CH) TO PR-ORD
              SUBTRACT 1 FROM PR-ORD
              IF PR-ORD < 48 OR PR-ORD > 57
                 EXIT PARAGRAPH
              END-IF
           END-PERFORM
           MOVE 1 TO PR-MATCH
           EXIT.

       PR-IS-OPENROUTER-HOST.
           MOVE 0 TO PR-OK
           MOVE PR-HOSTLEN TO PR-N
           PERFORM UNTIL PR-N <= 0 OR
              PR-HOST(PR-N:1) NOT = "."
              SUBTRACT 1 FROM PR-N
           END-PERFORM
           IF PR-N < 1
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO PR-TMP
           MOVE FUNCTION LOWER-CASE(PR-HOST(1:PR-N))
             TO PR-TMP(1:PR-N)
           IF PR-N = 13 AND PR-TMP(1:13) = "openrouter.ai"
              MOVE 1 TO PR-OK
           ELSE
              IF PR-N > 13 AND
                 PR-TMP(PR-N - 13:14) = ".openrouter.ai"
                 MOVE 1 TO PR-OK
              END-IF
           END-IF
           EXIT.

       PR-SET-REFUSED-BILLING.
           MOVE SPACES TO PR-BILL-REASON
           MOVE 0 TO PR-BILL-REASONLEN
           MOVE 0 TO PR-OK
           PERFORM PR-IS-OPENROUTER-HOST
           MOVE PR-STATUS TO PR-FMT-VAL
           PERFORM PR-FMT
           MOVE FUNCTION TRIM(PR-FMT-X) TO PR-FMT-X2
           MOVE 0 TO PR-N
           PERFORM VARYING PR-I FROM 1 BY 1 UNTIL PR-I > 18
              IF PR-FMT-X2(PR-I:1) = SPACE
                 EXIT PERFORM
              END-IF
              ADD 1 TO PR-N
           END-PERFORM
           IF PR-OK = 1
              IF PR-STATUS = 503 OR
                 (PR-STATUS >= 400 AND PR-STATUS < 500 AND
                  PR-STATUS NOT = 408 AND PR-STATUS NOT = 429)
                 MOVE "verified_zero" TO PR-BILL-STATUS
                 MOVE 13 TO PR-BILL-STATUSLEN
                 MOVE SPACES TO PR-BILL-REASON
                 STRING "openrouter_charges_no_refusal: HTTP "
                   PR-FMT-X2(1:PR-N) DELIMITED BY SIZE
                   INTO PR-BILL-REASON
                 END-STRING
                 PERFORM PR-TRIM-BILL-REASON
                 EXIT PARAGRAPH
              END-IF
           END-IF
           MOVE "unknown" TO PR-BILL-STATUS
           MOVE 7 TO PR-BILL-STATUSLEN
           MOVE SPACES TO PR-BILL-REASON
           STRING "http_error_" PR-FMT-X2(1:PR-N)
             DELIMITED BY SIZE INTO PR-BILL-REASON
           END-STRING
           PERFORM PR-TRIM-BILL-REASON
           EXIT.

       PR-SET-BILLING.
           MOVE SPACES TO PR-BILL-REASON
           MOVE 0 TO PR-BILL-REASONLEN
           IF PR-COST-INVALID = 1
              MOVE "unknown" TO PR-BILL-STATUS
              MOVE 7 TO PR-BILL-STATUSLEN
              MOVE "malformed_or_negative_usage_cost"
                TO PR-BILL-REASON
              PERFORM PR-TRIM-BILL-REASON
              EXIT PARAGRAPH
           END-IF
           IF PR-COST-PRESENT = 1
              IF PR-COST-PICOS > 0
                 MOVE "settled" TO PR-BILL-STATUS
                 MOVE 7 TO PR-BILL-STATUSLEN
                 EXIT PARAGRAPH
              END-IF
              IF PR-BILLINGLEN = 5 AND
                 PR-BILLING(1:5) = "local"
                 MOVE "verified_zero" TO PR-BILL-STATUS
                 MOVE 13 TO PR-BILL-STATUSLEN
                 MOVE "local_route_zero_cost" TO PR-BILL-REASON
                 PERFORM PR-TRIM-BILL-REASON
                 EXIT PARAGRAPH
              END-IF
              IF PR-BILLINGLEN = 12 AND
                 PR-BILLING(1:12) = "subscription"
                 MOVE "not_metered" TO PR-BILL-STATUS
                 MOVE 11 TO PR-BILL-STATUSLEN
                 MOVE "subscription_route" TO PR-BILL-REASON
                 PERFORM PR-TRIM-BILL-REASON
                 EXIT PARAGRAPH
              END-IF
              IF PR-BILLINGLEN = 7 AND
                 PR-BILLING(1:7) = "metered"
                 IF PR-PROMPT-PRESENT NOT = 1 OR
                    PR-COMPLETION-PRESENT NOT = 1 OR
                    PR-PROMPT < 0 OR PR-COMPLETION < 0 OR
                    PR-CACHED-INVALID = 1 OR
                    PR-REASONING-INVALID = 1
                    MOVE "unknown" TO PR-BILL-STATUS
                    MOVE 7 TO PR-BILL-STATUSLEN
                    MOVE "unverified_zero_token_counts"
                      TO PR-BILL-REASON
                    PERFORM PR-TRIM-BILL-REASON
                    EXIT PARAGRAPH
                 END-IF
                 IF PR-CACHED-PRESENT = 1 AND
                    PR-CACHED > PR-PROMPT
                    MOVE "unknown" TO PR-BILL-STATUS
                    MOVE 7 TO PR-BILL-STATUSLEN
                    MOVE "unverified_zero_token_counts"
                      TO PR-BILL-REASON
                    PERFORM PR-TRIM-BILL-REASON
                    EXIT PARAGRAPH
                 END-IF
                 IF PR-PROMPT = 0 AND PR-COMPLETION = 0 AND
                    (PR-REASONING-PRESENT NOT = 1 OR
                     PR-REASONING = 0)
                    MOVE "verified_zero" TO PR-BILL-STATUS
                    MOVE 13 TO PR-BILL-STATUSLEN
                    MOVE "zero_tokens_zero_cost" TO PR-BILL-REASON
                    PERFORM PR-TRIM-BILL-REASON
                    EXIT PARAGRAPH
                 END-IF
                 IF PR-CACHED-PRESENT = 1 AND
                    PR-CACHED = PR-PROMPT AND
                    PR-COMPLETION = 0 AND
                    (PR-REASONING-PRESENT NOT = 1 OR
                     PR-REASONING = 0)
                    MOVE "verified_zero" TO PR-BILL-STATUS
                    MOVE 13 TO PR-BILL-STATUSLEN
                    MOVE "verified_100pct_free_cache_hit"
                      TO PR-BILL-REASON
                    PERFORM PR-TRIM-BILL-REASON
                    EXIT PARAGRAPH
                 END-IF
                 MOVE "unknown" TO PR-BILL-STATUS
                 MOVE 7 TO PR-BILL-STATUSLEN
                 MOVE "zero_cost_on_paid_route_with_nonzero_tokens"
                   TO PR-BILL-REASON
                 PERFORM PR-TRIM-BILL-REASON
                 EXIT PARAGRAPH
              END-IF
              MOVE "unknown" TO PR-BILL-STATUS
              MOVE 7 TO PR-BILL-STATUSLEN
              MOVE "zero_cost_on_paid_route_with_nonzero_tokens"
                TO PR-BILL-REASON
              PERFORM PR-TRIM-BILL-REASON
              EXIT PARAGRAPH
           END-IF
           IF PR-BILLINGLEN = 5 AND PR-BILLING(1:5) = "local"
              MOVE "verified_zero" TO PR-BILL-STATUS
              MOVE 13 TO PR-BILL-STATUSLEN
              MOVE "local_route" TO PR-BILL-REASON
              PERFORM PR-TRIM-BILL-REASON
              EXIT PARAGRAPH
           END-IF
           IF PR-BILLINGLEN = 12 AND
              PR-BILLING(1:12) = "subscription"
              MOVE "not_metered" TO PR-BILL-STATUS
              MOVE 11 TO PR-BILL-STATUSLEN
              MOVE "subscription_route" TO PR-BILL-REASON
              PERFORM PR-TRIM-BILL-REASON
              EXIT PARAGRAPH
           END-IF
           MOVE "unknown" TO PR-BILL-STATUS
           MOVE 7 TO PR-BILL-STATUSLEN
           MOVE "missing_usage_cost" TO PR-BILL-REASON
           PERFORM PR-TRIM-BILL-REASON
           EXIT.

       PR-TRIM-BILL-REASON.
           MOVE 0 TO PR-BILL-REASONLEN
           PERFORM VARYING PR-I FROM 128 BY -1 UNTIL PR-I < 1
              IF PR-BILL-REASON(PR-I:1) NOT = SPACE
                 MOVE PR-I TO PR-BILL-REASONLEN
                 EXIT PERFORM
              END-IF
           END-PERFORM
           EXIT.

       PR-TRIM-ERROR-STR.
           MOVE 0 TO PR-ERROR-LEN
           PERFORM VARYING PR-I FROM 1024 BY -1 UNTIL PR-I < 1
              IF PR-ERROR-STR(PR-I:1) NOT = SPACE
                 MOVE PR-I TO PR-ERROR-LEN
                 EXIT PERFORM
              END-IF
           END-PERFORM
           MOVE 1 TO PR-ERROR-PRESENT
           EXIT.

       PR-FMT.
           MOVE PR-FMT-VAL TO PR-FMT-D
           MOVE PR-FMT-D TO PR-FMT-X
           EXIT.

       PR-EMIT-ERROR.
           IF PR-CALL-MODE = 1
              MOVE 0 TO L-REQBODYLEN
           END-IF
           MOVE SPACES TO PR-REPLY
           MOVE 0 TO PR-REPLYLEN
           MOVE SPACES TO PR-TMP
           STRING '{"status":"no_reply","error":' DELIMITED BY SIZE
             INTO PR-TMP
           END-STRING
           PERFORM PR-APPEND-REPLY-TMP
           MOVE PR-ERR TO PR-ESC-IN
           MOVE 0 TO PR-ESC-INLEN
           PERFORM VARYING PR-I FROM 1024 BY -1 UNTIL PR-I < 1
              IF PR-ERR(PR-I:1) NOT = SPACE
                 MOVE PR-I TO PR-ESC-INLEN
                 EXIT PERFORM
              END-IF
           END-PERFORM
           CALL "JSON-ESCAPE" USING PR-ESC-IN PR-ESC-INLEN PR-ESC
             PR-ESCMAX PR-ESCLEN PR-JERR
           STRING '"' PR-ESC(1:PR-ESCLEN) '"' DELIMITED BY SIZE
             INTO PR-REPLY(PR-REPLYLEN + 1:PR-ESCLEN + 2)
           END-STRING
           ADD PR-ESCLEN TO PR-REPLYLEN
           ADD 2 TO PR-REPLYLEN
           STRING '}' DELIMITED BY SIZE
             INTO PR-REPLY(PR-REPLYLEN + 1:1)
           END-STRING
           ADD 1 TO PR-REPLYLEN
           PERFORM PR-EMIT-OUTPUT
           EXIT.

       PR-APPEND-REPLY-TMP.
           MOVE PR-TMP TO PR-LENBUF
           MOVE 0 TO PR-LENBUF-LEN
           PERFORM VARYING PR-I FROM 4096 BY -1 UNTIL PR-I < 1
              IF PR-LENBUF(PR-I:1) NOT = SPACE
                 MOVE PR-I TO PR-LENBUF-LEN
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF PR-LENBUF-LEN > 0
              MOVE PR-LENBUF(1:PR-LENBUF-LEN)
                TO PR-REPLY(PR-REPLYLEN + 1:PR-LENBUF-LEN)
              ADD PR-LENBUF-LEN TO PR-REPLYLEN
           END-IF
           EXIT.

       PR-EMIT-REPLY.
           MOVE SPACES TO PR-REPLY
           MOVE 0 TO PR-REPLYLEN
           STRING '{"status":"' DELIMITED BY SIZE
             INTO PR-REPLY(1:11)
           END-STRING
           MOVE 11 TO PR-REPLYLEN
           MOVE PR-REPLY-STATUS(1:PR-REPLY-STATUSLEN)
             TO PR-REPLY(PR-REPLYLEN + 1:PR-REPLY-STATUSLEN)
           ADD PR-REPLY-STATUSLEN TO PR-REPLYLEN
           STRING '","http_status":' DELIMITED BY SIZE
             INTO PR-REPLY(PR-REPLYLEN + 1:17)
           END-STRING
           ADD 17 TO PR-REPLYLEN
           IF PR-HTTP-PRESENT = 1
              MOVE PR-STATUS TO PR-FMT-VAL
              PERFORM PR-FMT
              MOVE FUNCTION TRIM(PR-FMT-X) TO PR-FMT-X2
              MOVE 0 TO PR-N
              PERFORM VARYING PR-I FROM 1 BY 1 UNTIL PR-I > 18
                 IF PR-FMT-X2(PR-I:1) = SPACE
                    EXIT PERFORM
                 END-IF
                 ADD 1 TO PR-N
              END-PERFORM
              STRING PR-FMT-X2(1:PR-N) DELIMITED BY SIZE
                INTO PR-REPLY(PR-REPLYLEN + 1:PR-N)
              END-STRING
              ADD PR-N TO PR-REPLYLEN
           ELSE
              STRING 'null' DELIMITED BY SIZE
                INTO PR-REPLY(PR-REPLYLEN + 1:4)
              END-STRING
              ADD 4 TO PR-REPLYLEN
           END-IF
           STRING ',"response_model":' DELIMITED BY SIZE
             INTO PR-REPLY(PR-REPLYLEN + 1:19)
           END-STRING
           ADD 19 TO PR-REPLYLEN
           IF PR-RESP-MODELLEN > 0
              MOVE PR-RESP-MODEL(1:PR-RESP-MODELLEN)
                TO PR-ESC-IN(1:PR-RESP-MODELLEN)
              MOVE PR-RESP-MODELLEN TO PR-ESC-INLEN
              CALL "JSON-ESCAPE" USING PR-ESC-IN PR-ESC-INLEN PR-ESC
                PR-ESCMAX PR-ESCLEN PR-JERR
              STRING '"' PR-ESC(1:PR-ESCLEN) '"' DELIMITED BY SIZE
                INTO PR-REPLY(PR-REPLYLEN + 1:PR-ESCLEN + 2)
              END-STRING
              ADD PR-ESCLEN TO PR-REPLYLEN
              ADD 2 TO PR-REPLYLEN
           ELSE
              STRING '""' DELIMITED BY SIZE
                INTO PR-REPLY(PR-REPLYLEN + 1:2)
              END-STRING
              ADD 2 TO PR-REPLYLEN
           END-IF
           STRING ',"response_provider":' DELIMITED BY SIZE
             INTO PR-REPLY(PR-REPLYLEN + 1:21)
           END-STRING
           ADD 21 TO PR-REPLYLEN
           IF PR-RESP-PROVIDERLEN > 0
              MOVE PR-RESP-PROVIDER(1:PR-RESP-PROVIDERLEN)
                TO PR-ESC-IN(1:PR-RESP-PROVIDERLEN)
              MOVE PR-RESP-PROVIDERLEN TO PR-ESC-INLEN
              CALL "JSON-ESCAPE" USING PR-ESC-IN PR-ESC-INLEN PR-ESC
                PR-ESCMAX PR-ESCLEN PR-JERR
              STRING '"' PR-ESC(1:PR-ESCLEN) '"' DELIMITED BY SIZE
                INTO PR-REPLY(PR-REPLYLEN + 1:PR-ESCLEN + 2)
              END-STRING
              ADD PR-ESCLEN TO PR-REPLYLEN
              ADD 2 TO PR-REPLYLEN
           ELSE
              STRING '""' DELIMITED BY SIZE
                INTO PR-REPLY(PR-REPLYLEN + 1:2)
              END-STRING
              ADD 2 TO PR-REPLYLEN
           END-IF
           STRING ',"text":' DELIMITED BY SIZE
             INTO PR-REPLY(PR-REPLYLEN + 1:8)
           END-STRING
           ADD 8 TO PR-REPLYLEN
           MOVE PR-TEXT(1:PR-TEXTLEN) TO PR-ESC-IN(1:PR-TEXTLEN)
           MOVE PR-TEXTLEN TO PR-ESC-INLEN
           CALL "JSON-ESCAPE" USING PR-ESC-IN PR-ESC-INLEN PR-ESC
             PR-ESCMAX PR-ESCLEN PR-JERR
           STRING '"' PR-ESC(1:PR-ESCLEN) '"' DELIMITED BY SIZE
             INTO PR-REPLY(PR-REPLYLEN + 1:PR-ESCLEN + 2)
           END-STRING
           ADD PR-ESCLEN TO PR-REPLYLEN
           ADD 2 TO PR-REPLYLEN
           IF PR-TOOLCALLS-LEN > 0
              STRING ',"tool_calls":' DELIMITED BY SIZE
                INTO PR-REPLY(PR-REPLYLEN + 1:14)
              END-STRING
              ADD 14 TO PR-REPLYLEN
              MOVE PR-TOOLCALLS-JSON(1:PR-TOOLCALLS-LEN)
                TO PR-REPLY(PR-REPLYLEN + 1:PR-TOOLCALLS-LEN)
              ADD PR-TOOLCALLS-LEN TO PR-REPLYLEN
           END-IF
           IF PR-PROMPT-PRESENT = 1
              STRING ',"prompt_tokens":' DELIMITED BY SIZE
                INTO PR-REPLY(PR-REPLYLEN + 1:17)
              END-STRING
              ADD 17 TO PR-REPLYLEN
              MOVE PR-PROMPT TO PR-FMT-VAL
              PERFORM PR-FMT
              MOVE FUNCTION TRIM(PR-FMT-X) TO PR-FMT-X2
              MOVE 0 TO PR-N
              PERFORM VARYING PR-I FROM 1 BY 1 UNTIL PR-I > 18
                 IF PR-FMT-X2(PR-I:1) = SPACE
                    EXIT PERFORM
                 END-IF
                 ADD 1 TO PR-N
              END-PERFORM
              STRING PR-FMT-X2(1:PR-N) DELIMITED BY SIZE
                INTO PR-REPLY(PR-REPLYLEN + 1:PR-N)
              END-STRING
              ADD PR-N TO PR-REPLYLEN
           END-IF
           IF PR-COMPLETION-PRESENT = 1
              STRING ',"completion_tokens":' DELIMITED BY SIZE
                INTO PR-REPLY(PR-REPLYLEN + 1:21)
              END-STRING
              ADD 21 TO PR-REPLYLEN
              MOVE PR-COMPLETION TO PR-FMT-VAL
              PERFORM PR-FMT
              MOVE FUNCTION TRIM(PR-FMT-X) TO PR-FMT-X2
              MOVE 0 TO PR-N
              PERFORM VARYING PR-I FROM 1 BY 1 UNTIL PR-I > 18
                 IF PR-FMT-X2(PR-I:1) = SPACE
                    EXIT PERFORM
                 END-IF
                 ADD 1 TO PR-N
              END-PERFORM
              STRING PR-FMT-X2(1:PR-N) DELIMITED BY SIZE
                INTO PR-REPLY(PR-REPLYLEN + 1:PR-N)
              END-STRING
              ADD PR-N TO PR-REPLYLEN
           END-IF
           IF PR-CACHED-PRESENT = 1
              STRING ',"cached_tokens":' DELIMITED BY SIZE
                INTO PR-REPLY(PR-REPLYLEN + 1:18)
              END-STRING
              ADD 18 TO PR-REPLYLEN
              MOVE PR-CACHED TO PR-FMT-VAL
              PERFORM PR-FMT
              MOVE FUNCTION TRIM(PR-FMT-X) TO PR-FMT-X2
              MOVE 0 TO PR-N
              PERFORM VARYING PR-I FROM 1 BY 1 UNTIL PR-I > 18
                 IF PR-FMT-X2(PR-I:1) = SPACE
                    EXIT PERFORM
                 END-IF
                 ADD 1 TO PR-N
              END-PERFORM
              STRING PR-FMT-X2(1:PR-N) DELIMITED BY SIZE
                INTO PR-REPLY(PR-REPLYLEN + 1:PR-N)
              END-STRING
              ADD PR-N TO PR-REPLYLEN
           END-IF
           IF PR-REASONING-PRESENT = 1
              STRING ',"reasoning_tokens":' DELIMITED BY SIZE
                INTO PR-REPLY(PR-REPLYLEN + 1:21)
              END-STRING
              ADD 21 TO PR-REPLYLEN
              MOVE PR-REASONING TO PR-FMT-VAL
              PERFORM PR-FMT
              MOVE FUNCTION TRIM(PR-FMT-X) TO PR-FMT-X2
              MOVE 0 TO PR-N
              PERFORM VARYING PR-I FROM 1 BY 1 UNTIL PR-I > 18
                 IF PR-FMT-X2(PR-I:1) = SPACE
                    EXIT PERFORM
                 END-IF
                 ADD 1 TO PR-N
              END-PERFORM
              STRING PR-FMT-X2(1:PR-N) DELIMITED BY SIZE
                INTO PR-REPLY(PR-REPLYLEN + 1:PR-N)
              END-STRING
              ADD PR-N TO PR-REPLYLEN
           END-IF
           STRING ',"billing":{"status":"' DELIMITED BY SIZE
             INTO PR-REPLY(PR-REPLYLEN + 1:22)
           END-STRING
           ADD 22 TO PR-REPLYLEN
           MOVE PR-BILL-STATUS(1:PR-BILL-STATUSLEN)
             TO PR-REPLY(PR-REPLYLEN + 1:PR-BILL-STATUSLEN)
           ADD PR-BILL-STATUSLEN TO PR-REPLYLEN
           IF PR-BILL-STATUSLEN = 7 AND
              PR-BILL-STATUS(1:7) = "settled"
              STRING '","cost_picos":' DELIMITED BY SIZE
                INTO PR-REPLY(PR-REPLYLEN + 1:16)
              END-STRING
              ADD 16 TO PR-REPLYLEN
              MOVE PR-COST-PICOS TO PR-STR
              MOVE 30 TO PR-STRLEN
              PERFORM PR-EMIT-PICOS
           ELSE
              STRING '","reason":"' DELIMITED BY SIZE
                INTO PR-REPLY(PR-REPLYLEN + 1:12)
              END-STRING
              ADD 12 TO PR-REPLYLEN
              IF PR-BILL-REASONLEN > 0
                 MOVE PR-BILL-REASON(1:PR-BILL-REASONLEN)
                   TO PR-REPLY(PR-REPLYLEN + 1:PR-BILL-REASONLEN)
                 ADD PR-BILL-REASONLEN TO PR-REPLYLEN
              END-IF
              STRING '"' DELIMITED BY SIZE
                INTO PR-REPLY(PR-REPLYLEN + 1:1)
              END-STRING
              ADD 1 TO PR-REPLYLEN
           END-IF
           STRING '}' DELIMITED BY SIZE
             INTO PR-REPLY(PR-REPLYLEN + 1:1)
           END-STRING
           ADD 1 TO PR-REPLYLEN
           IF PR-ERROR-PRESENT = 1
              STRING ',"error":' DELIMITED BY SIZE
                INTO PR-REPLY(PR-REPLYLEN + 1:9)
              END-STRING
              ADD 9 TO PR-REPLYLEN
              MOVE PR-ERROR-STR(1:PR-ERROR-LEN)
                TO PR-ESC-IN(1:PR-ERROR-LEN)
              MOVE PR-ERROR-LEN TO PR-ESC-INLEN
              CALL "JSON-ESCAPE" USING PR-ESC-IN PR-ESC-INLEN PR-ESC
                PR-ESCMAX PR-ESCLEN PR-JERR
              STRING '"' PR-ESC(1:PR-ESCLEN) '"' DELIMITED BY SIZE
                INTO PR-REPLY(PR-REPLYLEN + 1:PR-ESCLEN + 2)
              END-STRING
              ADD PR-ESCLEN TO PR-REPLYLEN
              ADD 2 TO PR-REPLYLEN
           END-IF
           IF PR-AGAIN-PRESENT = 1
              STRING ',"again_in":' DELIMITED BY SIZE
                INTO PR-REPLY(PR-REPLYLEN + 1:12)
              END-STRING
              ADD 12 TO PR-REPLYLEN
              MOVE PR-AGAIN-IN TO PR-FMT-VAL
              PERFORM PR-FMT
              MOVE FUNCTION TRIM(PR-FMT-X) TO PR-FMT-X2
              MOVE 0 TO PR-N
              PERFORM VARYING PR-I FROM 1 BY 1 UNTIL PR-I > 18
                 IF PR-FMT-X2(PR-I:1) = SPACE
                    EXIT PERFORM
                 END-IF
                 ADD 1 TO PR-N
              END-PERFORM
              STRING PR-FMT-X2(1:PR-N) DELIMITED BY SIZE
                INTO PR-REPLY(PR-REPLYLEN + 1:PR-N)
              END-STRING
              ADD PR-N TO PR-REPLYLEN
           END-IF
           STRING '}' DELIMITED BY SIZE
             INTO PR-REPLY(PR-REPLYLEN + 1:1)
           END-STRING
           ADD 1 TO PR-REPLYLEN
           PERFORM PR-EMIT-OUTPUT
           EXIT.

       PR-EMIT-PICOS.
           MOVE 1 TO PR-J
           PERFORM UNTIL PR-J >= 30 OR PR-STR(PR-J:1) NOT = "0"
              ADD 1 TO PR-J
           END-PERFORM
           COMPUTE PR-N = 31 - PR-J
           IF PR-STR(PR-J:1) = "0"
              MOVE 1 TO PR-N
           END-IF
           STRING PR-STR(PR-J:PR-N) DELIMITED BY SIZE
             INTO PR-REPLY(PR-REPLYLEN + 1:PR-N)
           END-STRING
           ADD PR-N TO PR-REPLYLEN
           EXIT.

       PR-EMIT-OUTPUT.
           IF PR-CALL-MODE = 1
              IF L-OUTMAX < PR-REPLYLEN
                 MOVE "string_too_long" TO L-ERR
                 MOVE 0 TO L-REQBODYLEN
              ELSE
                 IF PR-REPLYLEN > 0
                    MOVE PR-REPLY(1:PR-REPLYLEN)
                      TO L-OUT(1:PR-REPLYLEN)
                 END-IF
                 MOVE PR-REPLYLEN TO L-OUTLEN
              END-IF
           ELSE
              DISPLAY PR-REPLY(1:PR-REPLYLEN)
           END-IF
           EXIT.

       END PROGRAM PROVIDER.
