       IDENTIFICATION DIVISION.
       PROGRAM-ID. DELEGATE-PREPARE-PROGRAM.
      * Lead-side delegate call validation and SubagentJob preparation.
      * Matches Rust subagents::Lead::prepare for local file-view roles.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 LP-INMAX PIC S9(9) COMP-5 VALUE 4194304.
       01 LP-SETTINGS PIC X(4194304).
       01 LP-SETTINGSLEN PIC S9(9) COMP-5.
       01 LP-ARGS PIC X(4194304).
       01 LP-ARGSLEN PIC S9(9) COMP-5.
       01 LP-JOBSBUF PIC X(4194304).
       01 LP-JOBSLEN PIC S9(9) COMP-5.
       01 LP-JOBSMAX PIC S9(9) COMP-5 VALUE 4194304.
       01 LP-ERRBUF PIC X(512).
       01 LP-FAIL PIC S9(4) COMP-5.
       01 LP-RC PIC S9(9) COMP-5.
       01 LP-STR PIC X(4194304).
       01 LP-STRLEN PIC S9(9) COMP-5.
       01 LP-TMP PIC X(4194304).
       01 LP-TMPLEN PIC S9(9) COMP-5.
       01 LP-LIT PIC X(8192).
       01 LP-LITLEN PIC S9(9) COMP-5.
       01 LP-ESC PIC X(4194304).
       01 LP-ESCLEN PIC S9(9) COMP-5.
       01 LP-ESC-MAX PIC S9(9) COMP-5 VALUE 4194304.
       01 LP-JERR PIC X(32).
       01 LP-JERRPOS PIC S9(9) COMP-5.
       01 LP-ROOT PIC S9(9) COMP-5.
       01 LP-CHILD PIC S9(9) COMP-5.
       01 LP-CHILD2 PIC S9(9) COMP-5.
       01 LP-ITEM PIC S9(9) COMP-5.
       01 LP-TYPE PIC S9(9) COMP-5.
       01 LP-CNT PIC S9(9) COMP-5.
       01 LP-OK PIC S9(9) COMP-5.
       01 LP-VAL PIC S9(18) COMP-5.
       01 LP-KEY PIC X(256).
       01 LP-KEYLEN PIC S9(9) COMP-5.
       01 LP-I PIC S9(9) COMP-5.
       01 LP-J PIC S9(9) COMP-5.
       01 LP-K PIC S9(9) COMP-5.
       01 LP-N PIC S9(9) COMP-5.
       01 LP-PTR PIC S9(9) COMP-5.
       01 LP-FMT-VAL PIC 9(18) COMP-5.
       01 LP-FMT-D PIC Z(17)9.
       01 LP-FMT-X PIC X(18).
       01 LP-FMT-S PIC X(32).
       01 LP-FMT-SLEN PIC S9(9) COMP-5.
       01 LP-FJ PIC S9(9) COMP-5.
       01 LP-FN PIC S9(9) COMP-5.
       01 LP-OUT-J PIC S9(9) COMP-5.
       01 LP-OUTLEN PIC S9(9) COMP-5.
       01 LP-OUTMAX PIC S9(9) COMP-5 VALUE 4194304.
       01 LP-LEAD-DIR PIC X(4096).
       01 LP-LEAD-DIRLEN PIC S9(9) COMP-5.
       01 LP-REQUESTS-IN PIC S9(9) COMP-5.
       01 LP-SEARCHES-IN PIC S9(9) COMP-5.
       01 LP-LEFT-MS PIC S9(18) COMP-5.
       01 LP-ACCEPT-UNKNOWN PIC S9(4) COMP-5.
       01 LP-BY-USER-IN PIC S9(4) COMP-5.
       01 LP-PATH PIC X(4096).
       01 LP-PATHLEN PIC S9(9) COMP-5.
       01 LP-PATH2 PIC X(4096).
       01 LP-PATH2LEN PIC S9(9) COMP-5.
       01 LP-REAL PIC X(4096).
       01 LP-REALLEN PIC S9(9) COMP-5.
       01 LP-EXISTS PIC S9(9) COMP-5.
       01 LP-ISREG PIC S9(9) COMP-5.
       01 LP-HOME PIC X(4096).
       01 LP-HOMELEN PIC S9(9) COMP-5.
       01 LP-SHORT PIC X(4096).
       01 LP-SHORTLEN PIC S9(9) COMP-5.

      * Settings projection.
       01 LP-CONFIG-DIR PIC X(4096).
       01 LP-CONFIG-DIRLEN PIC S9(9) COMP-5.
       01 LP-OFFER-COUNT PIC S9(9) COMP-5.
       01 LP-OFFERS.
          05 LP-OF OCCURS 64.
             10 LP-OF-ROUTE PIC X(256).
             10 LP-OF-ROUTELEN PIC S9(9) COMP-5.
       01 LP-SPEC-COUNT PIC S9(9) COMP-5.
       01 LP-SPECS.
          05 LP-SP OCCURS 64.
             10 LP-SP-ROLE PIC X(256).
             10 LP-SP-ROLELEN PIC S9(9) COMP-5.
       01 LP-DEL-COUNT PIC S9(9) COMP-5.
       01 LP-DELS.
          05 LP-DL OCCURS 64.
             10 LP-DL-TEXT PIC X(256).
             10 LP-DL-LEN PIC S9(9) COMP-5.
       01 LP-AUTO PIC S9(4) COMP-5.
       01 LP-ALLOW-COUNT PIC S9(9) COMP-5.
       01 LP-ALLOWS.
          05 LP-AL OCCURS 64.
             10 LP-AL-TEXT PIC X(256).
             10 LP-AL-LEN PIC S9(9) COMP-5.
       01 LP-VIEW-PRESENT PIC S9(4) COMP-5.
       01 LP-VIEW-WRITES PIC S9(4) COMP-5.
       01 LP-LIM-REQ PIC S9(18) COMP-5.
       01 LP-LIM-TOOL PIC S9(18) COMP-5.
       01 LP-LIM-WALL PIC S9(18) COMP-5.
       01 LP-LIM-SUBREQ PIC S9(18) COMP-5.
       01 LP-LIM-SEARCH PIC S9(18) COMP-5.
       01 LP-LIM-CONC PIC S9(18) COMP-5.

      * Assignment arguments.
       01 LP-ARG-COUNT PIC S9(9) COMP-5.
       01 LP-ARG-TABLE.
          05 LP-A OCCURS 8.
             10 LP-A-NAME PIC X(256).
             10 LP-A-NAMELEN PIC S9(9) COMP-5.
             10 LP-A-NAME-PRESENT PIC S9(4) COMP-5.
             10 LP-A-TASK-PRESENT PIC S9(4) COMP-5.
             10 LP-A-TASK-OFF PIC S9(9) COMP-5.
             10 LP-A-TASK-LEN PIC S9(9) COMP-5.
             10 LP-A-ROLE PIC X(256).
             10 LP-A-ROLELEN PIC S9(9) COMP-5.
             10 LP-A-ROLE-PRESENT PIC S9(4) COMP-5.
             10 LP-A-MODEL PIC X(256).
             10 LP-A-MODELLEN PIC S9(9) COMP-5.
             10 LP-A-MODEL-PRESENT PIC S9(4) COMP-5.
             10 LP-A-EFFORT PIC X(256).
             10 LP-A-EFFORTLEN PIC S9(9) COMP-5.
             10 LP-A-EFFORT-PRESENT PIC S9(4) COMP-5.
             10 LP-A-GIVE-COUNT PIC S9(9) COMP-5.
             10 LP-A-CHANGES PIC S9(4) COMP-5.
             10 LP-A-WEB-PRESENT PIC S9(4) COMP-5.
             10 LP-A-WEB PIC S9(4) COMP-5.
             10 LP-A-SEARCH-PRESENT PIC S9(4) COMP-5.
             10 LP-A-SEARCH PIC S9(4) COMP-5.
       01 LP-TASK-POOL PIC X(4194304).
       01 LP-TASK-USED PIC S9(9) COMP-5.
       01 LP-GIVE-TABLE.
          05 LP-GV OCCURS 128.
             10 LP-GV-TEXT PIC X(256).
             10 LP-GV-LEN PIC S9(9) COMP-5.

      * Journal reading fields.
       01 LP-PAYLOAD PIC X(4194304).
       01 LP-PAYLOADLEN PIC S9(9) COMP-5.
       01 LP-JROOT PIC S9(9) COMP-5.
       01 LP-JCHILD PIC S9(9) COMP-5.
       01 LP-JCHILD2 PIC S9(9) COMP-5.
       01 LP-JITEM PIC S9(9) COMP-5.
       01 LP-JTYPE PIC S9(9) COMP-5.
       01 LP-JCNT PIC S9(9) COMP-5.
       01 LP-JOK PIC S9(9) COMP-5.
       01 LP-JVAL PIC S9(18) COMP-5.
       01 LP-JKEY PIC X(256).
       01 LP-JKEYLEN PIC S9(9) COMP-5.
       01 LP-REC-COUNT PIC S9(9) COMP-5.
       01 LP-REC-IDX PIC S9(9) COMP-5.
       01 LP-REC-KIND PIC S9(4) COMP-5.
       01 LP-REC-ERR PIC X(512).
       01 LP-REC-TAILCODE PIC S9(4) COMP-5.
       01 LP-REC-TAILOFF PIC S9(18) COMP-5.
       01 LP-REC-TAILDET PIC X(512).
       01 LP-LEAD-ROLE PIC X(256).
       01 LP-LEAD-ROLELEN PIC S9(9) COMP-5.
       01 LP-TERMS-FOUND PIC S9(4) COMP-5.
       01 LP-FOLDER PIC X(4096).
       01 LP-FOLDERLEN PIC S9(9) COMP-5.
       01 LP-LEAD-ROUTE PIC X(256).
       01 LP-LEAD-ROUTELEN PIC S9(9) COMP-5.
       01 LP-LEAD-WRITES PIC S9(9) COMP-5.
       01 LP-LEAD-WEB PIC S9(4) COMP-5.
       01 LP-LEAD-SEARCH PIC S9(4) COMP-5.
       01 LP-LEAD-READS PIC S9(9) COMP-5.
       01 LP-USER-PRESENT PIC S9(4) COMP-5.
       01 LP-USER-TEXT PIC X(1048576).
       01 LP-USER-TEXTLEN PIC S9(9) COMP-5.
       01 LP-USER-PIPED PIC X(1048576).
       01 LP-USER-PIPEDLEN PIC S9(9) COMP-5.
       01 LP-USER-PIPED-PRESENT PIC S9(4) COMP-5.
       01 LP-EXISTS-FLAG PIC S9(4) COMP-5.
       01 LP-EXIST-ROLE PIC X(256).
       01 LP-EXIST-ROLELEN PIC S9(9) COMP-5.
       01 LP-EXIST-ROUTE PIC X(256).
       01 LP-EXIST-ROUTELEN PIC S9(9) COMP-5.
       01 LP-EXIST-WRITES PIC S9(9) COMP-5.
       01 LP-EXIST-WEB PIC S9(4) COMP-5.
       01 LP-EXIST-SEARCH PIC S9(4) COMP-5.
       01 LP-EXIST-TERMS PIC S9(4) COMP-5.
       01 LP-EXIST-DIR PIC X(4096).
       01 LP-EXIST-DIRLEN PIC S9(9) COMP-5.
       01 LP-EXIST-PATH PIC X(4096).
       01 LP-EXIST-PATHLEN PIC S9(9) COMP-5.
       01 LP-ENDING-STATE PIC X(16).
       01 LP-ENDING-WHY PIC X(4096).
       01 LP-ENDING-WHYLEN PIC S9(9) COMP-5.
       01 LP-ENDING-BYUSER PIC S9(4) COMP-5.
       01 LP-ANSWER PIC X(1048576).
       01 LP-ANSWERLEN PIC S9(9) COMP-5.
       01 LP-ANSWER-PRESENT PIC S9(4) COMP-5.

      * Specialist role fields.
       01 LP-ROLE-JSON PIC X(1048576).
       01 LP-ROLE-JSONLEN PIC S9(9) COMP-5.
       01 LP-ROLE-ERR PIC X(512).
       01 LP-SP-FROM PIC X(16).
       01 LP-SP-FROMLEN PIC S9(9) COMP-5.
       01 LP-SP-ROUTE-COUNT PIC S9(9) COMP-5.
       01 LP-SP-ROUTES.
          05 LP-SR OCCURS 64.
             10 LP-SR-TEXT PIC X(256).
             10 LP-SR-LEN PIC S9(9) COMP-5.
       01 LP-SP-PREF-PRESENT PIC S9(4) COMP-5.
       01 LP-SP-PREF PIC X(256).
       01 LP-SP-PREFLEN PIC S9(9) COMP-5.
       01 LP-SP-VIEW-PRESENT PIC S9(4) COMP-5.
       01 LP-SP-WRITE-COUNT PIC S9(9) COMP-5.
       01 LP-SP-LIM-REQ PIC S9(18) COMP-5.
       01 LP-SP-LIM-TOOL PIC S9(18) COMP-5.
       01 LP-SP-LIM-WALL PIC S9(18) COMP-5.
       01 LP-SP-LIM-SUBREQ PIC S9(18) COMP-5.
       01 LP-SP-LIM-SEARCH PIC S9(18) COMP-5.
       01 LP-SP-LIM-CONC PIC S9(18) COMP-5.
       01 LP-OPTIN-OK PIC S9(4) COMP-5.
       01 LP-OPTIN-ROOT PIC X(4096).
       01 LP-OPTIN-ROOTLEN PIC S9(9) COMP-5.
       01 LP-OPTIN-DIR PIC X(4096).
       01 LP-OPTIN-DIRLEN PIC S9(9) COMP-5.
       01 LP-OPTIN-COLON PIC S9(9) COMP-5.
       01 LP-OPTIN-NAME PIC X(256).
       01 LP-OPTIN-NAMELEN PIC S9(9) COMP-5.
       01 LP-OPTIN-REAL PIC X(4096).
       01 LP-OPTIN-REALLEN PIC S9(9) COMP-5.

      * Prepared jobs.
       01 LP-JOB-COUNT PIC S9(9) COMP-5.
       01 LP-JOB-TABLE.
          05 LP-JOB OCCURS 8.
             10 LP-J-NAME PIC X(256).
             10 LP-J-NAMELEN PIC S9(9) COMP-5.
             10 LP-J-TASK-OFF PIC S9(9) COMP-5.
             10 LP-J-TASK-LEN PIC S9(9) COMP-5.
             10 LP-J-ROLE PIC X(256).
             10 LP-J-ROLELEN PIC S9(9) COMP-5.
             10 LP-J-LEAD-ROLE PIC X(256).
             10 LP-J-LEAD-ROLELEN PIC S9(9) COMP-5.
             10 LP-J-GIVEN-OFF PIC S9(9) COMP-5.
             10 LP-J-GIVEN-LEN PIC S9(9) COMP-5.
             10 LP-J-GIVEN-PRESENT PIC S9(4) COMP-5.
             10 LP-J-ROUTE-PRESENT PIC S9(4) COMP-5.
             10 LP-J-ROUTE PIC X(256).
             10 LP-J-ROUTELEN PIC S9(9) COMP-5.
             10 LP-J-EFFORT-PRESENT PIC S9(4) COMP-5.
             10 LP-J-EFFORT PIC X(256).
             10 LP-J-EFFORTLEN PIC S9(9) COMP-5.
             10 LP-J-CHANGES PIC S9(4) COMP-5.
             10 LP-J-REQUESTS PIC S9(9) COMP-5.
             10 LP-J-TOOL-PRESENT PIC S9(4) COMP-5.
             10 LP-J-TOOL PIC S9(9) COMP-5.
             10 LP-J-CONC PIC S9(9) COMP-5.
             10 LP-J-SECONDS PIC S9(9) COMP-5.
             10 LP-J-ROUTE-EXPLICIT PIC S9(4) COMP-5.
       01 LP-GIVEN-POOL PIC X(4194304).
       01 LP-GIVEN-USED PIC S9(9) COMP-5.

      * Given quoting and enclose helpers.
       01 LP-GIVEN PIC X(1048576).
       01 LP-GIVENLEN PIC S9(9) COMP-5.
       01 LP-GIVEN-PRESENT PIC S9(4) COMP-5.
       01 LP-GPART PIC X(1048576).
       01 LP-GPARTLEN PIC S9(9) COMP-5.
       01 LP-ENC-IN PIC X(1048576).
       01 LP-ENC-INLEN PIC S9(9) COMP-5.
       01 LP-ENC-OUT PIC X(1048576).
       01 LP-ENC-OUTLEN PIC S9(9) COMP-5.
       01 LP-ENC-TMP PIC X(1048576).
       01 LP-ENC-TMPLEN PIC S9(9) COMP-5.
       01 LP-ENC-TAG PIC X(32).
       01 LP-ENC-TAGLEN PIC S9(9) COMP-5.
       01 LP-ENC-ATTR PIC X(512).
       01 LP-ENC-ATTRLEN PIC S9(9) COMP-5.
       01 LP-ENC-PREFIX PIC X(16).
       01 LP-ENC-PREFIXLEN PIC S9(9) COMP-5.
       01 LP-ENC-N PIC S9(9) COMP-5.
       01 LP-ENC-I PIC S9(9) COMP-5.
       01 LP-ENC-J PIC S9(9) COMP-5.
       01 LP-ENC-FOUND PIC S9(4) COMP-5.
       01 LP-ENC-PHASE PIC S9(9) COMP-5.
       01 LP-ENC-ERR PIC S9(4) COMP-5.

      * Prepare loop working fields.
       01 LP-JOB-REQ PIC S9(9) COMP-5.
       01 LP-JOB-TOOL-PRESENT PIC S9(4) COMP-5.
       01 LP-JOB-TOOL PIC S9(9) COMP-5.
       01 LP-JOB-SECONDS PIC S9(9) COMP-5.
       01 LP-JOB-CONC PIC S9(9) COMP-5.
       01 LP-JOB-ROLE PIC X(256).
       01 LP-JOB-ROLELEN PIC S9(9) COMP-5.
       01 LP-JOB-ROUTE-PRESENT PIC S9(4) COMP-5.
       01 LP-JOB-ROUTE PIC X(256).
       01 LP-JOB-ROUTELEN PIC S9(9) COMP-5.
       01 LP-JOB-ROUTE-EXPLICIT PIC S9(4) COMP-5.
       01 LP-REQ-ROLE-PRESENT PIC S9(4) COMP-5.
       01 LP-REQ-ROLE PIC X(256).
       01 LP-REQ-ROLELEN PIC S9(9) COMP-5.
       01 LP-REQ-ROUTE-PRESENT PIC S9(4) COMP-5.
       01 LP-REQ-ROUTE PIC X(256).
       01 LP-REQ-ROUTELEN PIC S9(9) COMP-5.
       01 LP-USES-WEB PIC S9(4) COMP-5.
       01 LP-USES-SEARCH PIC S9(4) COMP-5.
       01 LP-CHANGES PIC S9(4) COMP-5.
       01 LP-EXISTING PIC S9(4) COMP-5.
       01 LP-ELIG-COUNT PIC S9(9) COMP-5.
       01 LP-ELIG.
          05 LP-EL OCCURS 64.
             10 LP-EL-TEXT PIC X(256).
             10 LP-EL-LEN PIC S9(9) COMP-5.
       01 LP-CHOSEN-ROUTE PIC X(256).
       01 LP-CHOSEN-ROUTELEN PIC S9(9) COMP-5.
       01 LP-TEMP-COUNT PIC S9(9) COMP-5.
       01 LP-GIVE-IDX PIC S9(9) COMP-5.
       01 LP-GIVE-OFF PIC S9(9) COMP-5.
       01 LP-GIVE-LEN PIC S9(9) COMP-5.
       01 LP-GIVE-NAME PIC X(256).
       01 LP-GIVE-NAMELEN PIC S9(9) COMP-5.
       01 LP-TASK-TRIM-START PIC S9(9) COMP-5.
       01 LP-TASK-TRIM-END PIC S9(9) COMP-5.
       01 LP-REQUEST-LIMIT-DESC PIC X(64).
       01 LP-REQUEST-LIMIT-DESCLEN PIC S9(9) COMP-5.
       01 LP-SAVE-I PIC S9(9) COMP-5.
       01 LP-SET-NODE PIC S9(9) COMP-5.
       01 LP-OUTCOME-NODE PIC S9(9) COMP-5.
       01 LP-SPEC-NAME PIC X(256).
       01 LP-SPEC-NAMELEN PIC S9(9) COMP-5.
       01 LP-BASE-REQ PIC S9(9) COMP-5.
       01 LP-BASE-TOOL-PRESENT PIC S9(4) COMP-5.
       01 LP-BASE-TOOL PIC S9(9) COMP-5.
       01 LP-BASE-SECONDS PIC S9(9) COMP-5.
       01 LP-BASE-CONC PIC S9(9) COMP-5.
       01 LP-ARGS-NODE PIC S9(9) COMP-5.
       01 LP-GIVE-NODE PIC S9(9) COMP-5.
       01 LP-CUR-REC PIC S9(9) COMP-5.
       01 LP-TEMP-ROUTE PIC X(256).
       01 LP-TEMP-ROUTELEN PIC S9(9) COMP-5.
       01 LP-TEMP-ROUTE2 PIC X(256).
       01 LP-TEMP-ROUTE2LEN PIC S9(9) COMP-5.
       01 LP-DEFAULT-ROUTE-PRESENT PIC S9(4) COMP-5.
       01 LP-DEFAULT-ROUTE PIC X(256).
       01 LP-DEFAULT-ROUTELEN PIC S9(9) COMP-5.
       01 LP-ROUTE-FOUND PIC S9(4) COMP-5.
       01 LP-PARENT-ROUTE-PRESENT PIC S9(4) COMP-5.
       01 LP-PARENT-ROUTE PIC X(256).
       01 LP-PARENT-ROUTELEN PIC S9(9) COMP-5.
       01 LP-LEAD-ROUTE-ALLOWED PIC S9(4) COMP-5.
       01 LP-GIVEN-OFF PIC S9(9) COMP-5.
       01 LP-WORKER-MODE PIC S9(4) COMP-5.
       01 LP-WORKER-PID PIC S9(9) COMP-5.
       01 LP-GIVEN-LEN PIC S9(9) COMP-5.
       01 LP-ARG-FIELD-COUNT PIC S9(9) COMP-5.
       01 LP-GIVE-J PIC S9(9) COMP-5.
       01 LP-GIVE-CNT PIC S9(9) COMP-5.
       01 LP-PARENT-ROLE-JSON PIC X(1048576).
       01 LP-PARENT-ROLE-JSONLEN PIC S9(9) COMP-5.
       01 LP-PR-COUNT PIC S9(9) COMP-5.
       01 LP-RI-J PIC S9(9) COMP-5.
       01 LP-AED-J PIC S9(9) COMP-5.
       01 LP-AER-J PIC S9(9) COMP-5.
       01 LP-PRM-J PIC S9(9) COMP-5.
       01 LP-PR-TABLE.
          05 LP-PR OCCURS 64.
             10 LP-PR-TEXT PIC X(256).
             10 LP-PR-LEN PIC S9(9) COMP-5.

       LINKAGE SECTION.
       01 L-SETTINGS PIC X(4194304).
       01 L-SETTINGSLEN PIC S9(9) COMP-5.
       01 L-LEAD PIC X(4096).
       01 L-LEADLEN PIC S9(9) COMP-5.
       01 L-REQUESTS PIC S9(9) COMP-5.
       01 L-SEARCHES PIC S9(9) COMP-5.
       01 L-LEFT-MS PIC S9(18) COMP-5.
       01 L-ACCEPT-UNKNOWN PIC S9(4) COMP-5.
       01 L-BY-USER PIC S9(4) COMP-5.
       01 L-ARGS PIC X(4194304).
       01 L-ARGSLEN PIC S9(9) COMP-5.
       01 L-JOBS PIC X(4194304).
       01 L-JOBSMAX PIC S9(9) COMP-5.
       01 L-JOBSLEN PIC S9(9) COMP-5.
       01 L-ERR PIC X(512).
       PROCEDURE DIVISION.
       ENTRY "DELEGATE-PREPARE" USING
             L-SETTINGS L-SETTINGSLEN
             L-LEAD L-LEADLEN
             L-REQUESTS L-SEARCHES L-LEFT-MS
             L-ACCEPT-UNKNOWN L-BY-USER
             L-ARGS L-ARGSLEN
             L-JOBS L-JOBSMAX L-JOBSLEN L-ERR.
           MOVE SPACES TO L-ERR L-JOBS
           MOVE 0 TO LP-WORKER-MODE
           MOVE 0 TO L-JOBSLEN LP-FAIL
           PERFORM LP-INIT
           MOVE L-SETTINGS(1:L-SETTINGSLEN)
             TO LP-SETTINGS(1:L-SETTINGSLEN)
           MOVE L-SETTINGSLEN TO LP-SETTINGSLEN
           MOVE L-LEAD(1:L-LEADLEN) TO LP-LEAD-DIR(1:L-LEADLEN)
           MOVE L-LEADLEN TO LP-LEAD-DIRLEN
           MOVE L-REQUESTS TO LP-REQUESTS-IN
           MOVE L-SEARCHES TO LP-SEARCHES-IN
           MOVE L-LEFT-MS TO LP-LEFT-MS
           MOVE L-ACCEPT-UNKNOWN TO LP-ACCEPT-UNKNOWN
           MOVE L-BY-USER TO LP-BY-USER-IN
           MOVE L-ARGS(1:L-ARGSLEN) TO LP-ARGS(1:L-ARGSLEN)
           MOVE L-ARGSLEN TO LP-ARGSLEN
           PERFORM LP-PARSE-SETTINGS
           IF LP-FAIL = 0
              PERFORM LP-PARSE-ARGS
           END-IF
           IF LP-FAIL = 0
              PERFORM LP-CHECK-GLOBAL-RULES
           END-IF
           IF LP-FAIL = 0
              PERFORM LP-READ-LEAD-THREAD
           END-IF
           IF LP-FAIL = 0
              PERFORM LP-PREPARE-JOBS
           END-IF
           IF LP-FAIL = 0
              IF LP-WORKER-MODE = 1
                 PERFORM LP-EMIT-WORKER-JOBS
              ELSE
                 PERFORM LP-EMIT-JOBS
              END-IF
           END-IF
           IF LP-FAIL = 1
              MOVE LP-ERRBUF TO L-ERR
              GOBACK
           END-IF
           IF LP-JOBSLEN > L-JOBSMAX
              MOVE "resource_limit: prepared jobs too large" TO L-ERR
              GOBACK
           END-IF
           MOVE LP-JOBSBUF(1:LP-JOBSLEN) TO L-JOBS(1:LP-JOBSLEN)
           MOVE LP-JOBSLEN TO L-JOBSLEN
           GOBACK.

       ENTRY "DELEGATE-PREPARE-WORKER" USING
             L-SETTINGS L-SETTINGSLEN
             L-LEAD L-LEADLEN
             L-REQUESTS L-SEARCHES L-LEFT-MS
             L-ACCEPT-UNKNOWN L-BY-USER
             L-ARGS L-ARGSLEN
             L-JOBS L-JOBSMAX L-JOBSLEN L-ERR.
           MOVE SPACES TO L-ERR L-JOBS
           MOVE 1 TO LP-WORKER-MODE
           MOVE 0 TO L-JOBSLEN LP-FAIL
           PERFORM LP-INIT
           MOVE L-SETTINGS(1:L-SETTINGSLEN)
             TO LP-SETTINGS(1:L-SETTINGSLEN)
           MOVE L-SETTINGSLEN TO LP-SETTINGSLEN
           MOVE L-LEAD(1:L-LEADLEN) TO LP-LEAD-DIR(1:L-LEADLEN)
           MOVE L-LEADLEN TO LP-LEAD-DIRLEN
           MOVE L-REQUESTS TO LP-REQUESTS-IN
           MOVE L-SEARCHES TO LP-SEARCHES-IN
           MOVE L-LEFT-MS TO LP-LEFT-MS
           MOVE L-ACCEPT-UNKNOWN TO LP-ACCEPT-UNKNOWN
           MOVE L-BY-USER TO LP-BY-USER-IN
           MOVE L-ARGS(1:L-ARGSLEN) TO LP-ARGS(1:L-ARGSLEN)
           MOVE L-ARGSLEN TO LP-ARGSLEN
           PERFORM LP-PARSE-SETTINGS
           IF LP-FAIL = 0
              PERFORM LP-PARSE-ARGS
           END-IF
           IF LP-FAIL = 0
              PERFORM LP-CHECK-GLOBAL-RULES
           END-IF
           IF LP-FAIL = 0
              PERFORM LP-READ-LEAD-THREAD
           END-IF
           IF LP-FAIL = 0
              PERFORM LP-PREPARE-JOBS
           END-IF
           IF LP-FAIL = 0
              IF LP-WORKER-MODE = 1
                 PERFORM LP-EMIT-WORKER-JOBS
              ELSE
                 PERFORM LP-EMIT-JOBS
              END-IF
           END-IF
           IF LP-FAIL = 1
              MOVE LP-ERRBUF TO L-ERR
              GOBACK
           END-IF
           IF LP-JOBSLEN > L-JOBSMAX
              MOVE "resource_limit: prepared jobs too large" TO L-ERR
              GOBACK
           END-IF
           MOVE LP-JOBSBUF(1:LP-JOBSLEN) TO L-JOBS(1:LP-JOBSLEN)
           MOVE LP-JOBSLEN TO L-JOBSLEN
           GOBACK.

       LP-INIT.
           MOVE 0 TO LP-FAIL LP-OUTLEN LP-JOB-COUNT
           MOVE 0 TO LP-OFFER-COUNT LP-SPEC-COUNT LP-DEL-COUNT
           MOVE 0 TO LP-ALLOW-COUNT LP-AUTO LP-VIEW-PRESENT
           MOVE 0 TO LP-VIEW-WRITES LP-ARG-COUNT LP-TASK-USED
           MOVE 0 TO LP-GIVEN-USED LP-LEAD-ROLELEN LP-TERMS-FOUND
           MOVE 0 TO LP-FOLDERLEN LP-LEAD-ROUTELEN LP-LEAD-WRITES
           MOVE 0 TO LP-LEAD-WEB LP-LEAD-SEARCH LP-LEAD-READS
           MOVE 0 TO LP-USER-PRESENT LP-USER-TEXTLEN
           MOVE 0 TO LP-USER-PIPEDLEN LP-USER-PIPED-PRESENT
           MOVE 0 TO LP-CONFIG-DIRLEN
           MOVE 20 TO LP-LIM-REQ
           MOVE 40 TO LP-LIM-TOOL
           MOVE 600 TO LP-LIM-WALL
           MOVE 100 TO LP-LIM-SUBREQ
           MOVE 40 TO LP-LIM-SEARCH
           MOVE 8 TO LP-LIM-CONC
           MOVE SPACES TO LP-ERRBUF LP-LIT LP-STR
           MOVE SPACES TO LP-LEAD-ROLE LP-FOLDER LP-LEAD-ROUTE
           MOVE SPACES TO LP-USER-TEXT LP-USER-PIPED
           MOVE SPACES TO LP-ROLE-JSON LP-ROLE-ERR.

       LP-FIND-SET.
           CALL "JSON-FIND" USING LP-ROOT LP-KEY LP-KEYLEN LP-CHILD
           EXIT.

       LP-FIND-PAYLOAD.
           CALL "JSON-FIND" USING LP-JROOT LP-JKEY LP-JKEYLEN
             LP-JCHILD
           EXIT.

       LP-SET-ERR.
           MOVE SPACES TO LP-ERRBUF
           IF LP-LITLEN > 0
              MOVE LP-LIT(1:LP-LITLEN) TO LP-ERRBUF(1:LP-LITLEN)
           END-IF
           MOVE 1 TO LP-FAIL.

       LP-APPEND-ERR-LIT.
           MOVE 0 TO LP-LITLEN
           PERFORM VARYING LP-J FROM 8192 BY -1 UNTIL LP-J < 1
              IF LP-LIT(LP-J:1) NOT = SPACE
                 MOVE LP-J TO LP-LITLEN
                 EXIT PERFORM
              END-IF
           END-PERFORM
           MOVE 0 TO LP-N
           PERFORM VARYING LP-J FROM 512 BY -1 UNTIL LP-J < 1
              IF LP-ERRBUF(LP-J:1) NOT = SPACE
                 MOVE LP-J TO LP-N
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF LP-N + LP-LITLEN <= 512 AND LP-LITLEN > 0
              MOVE LP-LIT(1:LP-LITLEN)
                TO LP-ERRBUF(LP-N + 1:LP-LITLEN)
           END-IF.

       LP-PARSE-SETTINGS.
           MOVE SPACES TO LP-JERR
           CALL "JSON-PARSE" USING LP-SETTINGS LP-SETTINGSLEN
             LP-ROOT LP-JERR LP-JERRPOS
           IF LP-ROOT = 0
              MOVE 1 TO LP-FAIL
              MOVE "invalid settings JSON" TO LP-ERRBUF
              EXIT PARAGRAPH
           END-IF
           MOVE "config_dir" TO LP-KEY
           MOVE 10 TO LP-KEYLEN
           PERFORM LP-FIND-SET
           IF LP-CHILD > 0
              CALL "JSON-TYPE" USING LP-CHILD LP-TYPE
              IF LP-TYPE = 3
                 CALL "JSON-GET-STRING" USING LP-CHILD LP-CONFIG-DIR
                   4096 LP-CONFIG-DIRLEN LP-JERR
              END-IF
           END-IF
           MOVE "subagents" TO LP-KEY
           MOVE 9 TO LP-KEYLEN
           PERFORM LP-FIND-SET
           IF LP-CHILD > 0
              CALL "JSON-ARRAY-COUNT" USING LP-CHILD LP-CNT
              IF LP-CNT > 64
                 MOVE 64 TO LP-CNT
              END-IF
              MOVE LP-CHILD TO LP-SET-NODE
              PERFORM VARYING LP-I FROM 1 BY 1 UNTIL LP-I > LP-CNT
                 CALL "JSON-ARRAY-AT" USING LP-SET-NODE LP-I LP-ITEM
                 MOVE LP-ITEM TO LP-CHILD
                 MOVE "route" TO LP-KEY
                 MOVE 5 TO LP-KEYLEN
                 CALL "JSON-FIND" USING LP-CHILD LP-KEY LP-KEYLEN
                   LP-CHILD2
                 IF LP-CHILD2 > 0
                    CALL "JSON-GET-STRING" USING LP-CHILD2 LP-STR
                      1048576 LP-STRLEN LP-JERR
                    IF LP-JERR = SPACES AND LP-STRLEN <= 256
                       ADD 1 TO LP-OFFER-COUNT
                       MOVE LP-STRLEN
                         TO LP-OF-ROUTELEN(LP-OFFER-COUNT)
                       IF LP-STRLEN > 0
                          MOVE LP-STR(1:LP-STRLEN)
                            TO LP-OF-ROUTE(LP-OFFER-COUNT)
                              (1:LP-STRLEN)
                       END-IF
                    END-IF
                 END-IF
              END-PERFORM
           END-IF
           MOVE "specialists" TO LP-KEY
           MOVE 11 TO LP-KEYLEN
           PERFORM LP-FIND-SET
           IF LP-CHILD > 0
              CALL "JSON-ARRAY-COUNT" USING LP-CHILD LP-CNT
              IF LP-CNT > 64
                 MOVE 64 TO LP-CNT
              END-IF
              MOVE LP-CHILD TO LP-SET-NODE
              PERFORM VARYING LP-I FROM 1 BY 1 UNTIL LP-I > LP-CNT
                 CALL "JSON-ARRAY-AT" USING LP-SET-NODE LP-I LP-ITEM
                 MOVE LP-ITEM TO LP-CHILD
                 MOVE "role" TO LP-KEY
                 MOVE 4 TO LP-KEYLEN
                 CALL "JSON-FIND" USING LP-CHILD LP-KEY LP-KEYLEN
                   LP-CHILD2
                 IF LP-CHILD2 > 0
                    CALL "JSON-GET-STRING" USING LP-CHILD2 LP-STR
                      1048576 LP-STRLEN LP-JERR
                    IF LP-JERR = SPACES AND LP-STRLEN <= 256
                       ADD 1 TO LP-SPEC-COUNT
                       MOVE LP-STRLEN
                         TO LP-SP-ROLELEN(LP-SPEC-COUNT)
                       IF LP-STRLEN > 0
                          MOVE LP-STR(1:LP-STRLEN)
                            TO LP-SP-ROLE(LP-SPEC-COUNT)
                              (1:LP-STRLEN)
                       END-IF
                    END-IF
                 END-IF
              END-PERFORM
           END-IF
           MOVE "delegate_roles" TO LP-KEY
           MOVE 14 TO LP-KEYLEN
           PERFORM LP-FIND-SET
           IF LP-CHILD > 0
              CALL "JSON-ARRAY-COUNT" USING LP-CHILD LP-CNT
              IF LP-CNT > 64
                 MOVE 64 TO LP-CNT
              END-IF
              MOVE LP-CHILD TO LP-SET-NODE
              PERFORM VARYING LP-I FROM 1 BY 1 UNTIL LP-I > LP-CNT
                 CALL "JSON-ARRAY-AT" USING LP-SET-NODE LP-I LP-ITEM
                 CALL "JSON-GET-STRING" USING LP-ITEM LP-STR
                   1048576 LP-STRLEN LP-JERR
                 IF LP-JERR = SPACES AND LP-STRLEN <= 256
                    ADD 1 TO LP-DEL-COUNT
                    MOVE LP-STRLEN TO LP-DL-LEN(LP-DEL-COUNT)
                    IF LP-STRLEN > 0
                       MOVE LP-STR(1:LP-STRLEN)
                         TO LP-DL-TEXT(LP-DEL-COUNT)(1:LP-STRLEN)
                    END-IF
                 END-IF
              END-PERFORM
           END-IF
           MOVE "auto_delegate" TO LP-KEY
           MOVE 13 TO LP-KEYLEN
           PERFORM LP-FIND-SET
           IF LP-CHILD > 0
              CALL "JSON-GET-BOOL" USING LP-CHILD LP-VAL LP-OK
              IF LP-OK = 1
                 MOVE LP-VAL TO LP-AUTO
              END-IF
           END-IF
           MOVE "allow_project_roles" TO LP-KEY
           MOVE 19 TO LP-KEYLEN
           PERFORM LP-FIND-SET
           IF LP-CHILD > 0
              CALL "JSON-ARRAY-COUNT" USING LP-CHILD LP-CNT
              IF LP-CNT > 64
                 MOVE 64 TO LP-CNT
              END-IF
              MOVE LP-CHILD TO LP-SET-NODE
              PERFORM VARYING LP-I FROM 1 BY 1 UNTIL LP-I > LP-CNT
                 CALL "JSON-ARRAY-AT" USING LP-SET-NODE LP-I LP-ITEM
                 CALL "JSON-GET-STRING" USING LP-ITEM LP-STR
                   1048576 LP-STRLEN LP-JERR
                 IF LP-JERR = SPACES AND LP-STRLEN <= 256
                    ADD 1 TO LP-ALLOW-COUNT
                    MOVE LP-STRLEN TO LP-AL-LEN(LP-ALLOW-COUNT)
                    IF LP-STRLEN > 0
                       MOVE LP-STR(1:LP-STRLEN)
                         TO LP-AL-TEXT(LP-ALLOW-COUNT)(1:LP-STRLEN)
                    END-IF
                 END-IF
              END-PERFORM
           END-IF
           MOVE "view" TO LP-KEY
           MOVE 4 TO LP-KEYLEN
           PERFORM LP-FIND-SET
           IF LP-CHILD > 0
              CALL "JSON-TYPE" USING LP-CHILD LP-TYPE
              IF LP-TYPE = 1
                 MOVE 1 TO LP-VIEW-PRESENT
                 MOVE LP-CHILD TO LP-CHILD2
                 MOVE "write" TO LP-KEY
                 MOVE 5 TO LP-KEYLEN
                 CALL "JSON-FIND" USING LP-CHILD2 LP-KEY LP-KEYLEN
                   LP-ITEM
                 IF LP-ITEM > 0
                    CALL "JSON-ARRAY-COUNT" USING LP-ITEM LP-CNT
                    IF LP-CNT > 0
                       MOVE 1 TO LP-VIEW-WRITES
                    END-IF
                 END-IF
              END-IF
           END-IF
           MOVE "limits" TO LP-KEY
           MOVE 6 TO LP-KEYLEN
           PERFORM LP-FIND-SET
           IF LP-CHILD > 0
              CALL "JSON-TYPE" USING LP-CHILD LP-TYPE
              IF LP-TYPE = 1
                 MOVE LP-CHILD TO LP-CHILD2
                 MOVE "max_requests" TO LP-KEY
                 MOVE 12 TO LP-KEYLEN
                 CALL "JSON-FIND" USING LP-CHILD2 LP-KEY LP-KEYLEN
                   LP-ITEM
                 IF LP-ITEM > 0
                    CALL "JSON-GET-INT" USING LP-ITEM LP-VAL LP-OK
                    IF LP-OK = 1
                       MOVE LP-VAL TO LP-LIM-REQ
                    END-IF
                 END-IF
                 MOVE "max_tool_calls" TO LP-KEY
                 MOVE 14 TO LP-KEYLEN
                 CALL "JSON-FIND" USING LP-CHILD2 LP-KEY LP-KEYLEN
                   LP-ITEM
                 IF LP-ITEM > 0
                    CALL "JSON-GET-INT" USING LP-ITEM LP-VAL LP-OK
                    IF LP-OK = 1
                       MOVE LP-VAL TO LP-LIM-TOOL
                    END-IF
                 END-IF
                 MOVE "max_wall_seconds" TO LP-KEY
                 MOVE 16 TO LP-KEYLEN
                 CALL "JSON-FIND" USING LP-CHILD2 LP-KEY LP-KEYLEN
                   LP-ITEM
                 IF LP-ITEM > 0
                    CALL "JSON-GET-INT" USING LP-ITEM LP-VAL LP-OK
                    IF LP-OK = 1
                       MOVE LP-VAL TO LP-LIM-WALL
                    END-IF
                 END-IF
                 MOVE "max_subagent_requests" TO LP-KEY
                 MOVE 21 TO LP-KEYLEN
                 CALL "JSON-FIND" USING LP-CHILD2 LP-KEY LP-KEYLEN
                   LP-ITEM
                 IF LP-ITEM > 0
                    CALL "JSON-GET-INT" USING LP-ITEM LP-VAL LP-OK
                    IF LP-OK = 1
                       MOVE LP-VAL TO LP-LIM-SUBREQ
                    END-IF
                 END-IF
                 MOVE "max_searches" TO LP-KEY
                 MOVE 12 TO LP-KEYLEN
                 CALL "JSON-FIND" USING LP-CHILD2 LP-KEY LP-KEYLEN
                   LP-ITEM
                 IF LP-ITEM > 0
                    CALL "JSON-GET-INT" USING LP-ITEM LP-VAL LP-OK
                    IF LP-OK = 1
                       MOVE LP-VAL TO LP-LIM-SEARCH
                    END-IF
                 END-IF
                 MOVE "max_subagent_concurrency" TO LP-KEY
                 MOVE 24 TO LP-KEYLEN
                 CALL "JSON-FIND" USING LP-CHILD2 LP-KEY LP-KEYLEN
                   LP-ITEM
                 IF LP-ITEM > 0
                    CALL "JSON-GET-INT" USING LP-ITEM LP-VAL LP-OK
                    IF LP-OK = 1
                       MOVE LP-VAL TO LP-LIM-CONC
                    END-IF
                 END-IF
              END-IF
           END-IF.

       LP-PARSE-ARGS.
           MOVE SPACES TO LP-JERR
           CALL "JSON-PARSE" USING LP-ARGS LP-ARGSLEN LP-ROOT
             LP-JERR LP-JERRPOS
           IF LP-ROOT = 0
              MOVE 1 TO LP-FAIL
              MOVE SPACES TO LP-ERRBUF
              STRING "invalid_tool_arguments: invalid JSON: "
                FUNCTION TRIM(LP-JERR)
                DELIMITED BY SIZE INTO LP-ERRBUF
              END-STRING
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING LP-ROOT LP-TYPE
           IF LP-TYPE NOT = 1
              MOVE 1 TO LP-FAIL
              MOVE "invalid_tool_arguments: expected an object"
                TO LP-ERRBUF
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-OBJECT-COUNT" USING LP-ROOT LP-CNT
           MOVE 0 TO LP-CHILD2
           PERFORM VARYING LP-I FROM 1 BY 1 UNTIL LP-I > LP-CNT
              CALL "JSON-OBJECT-AT" USING LP-ROOT LP-I LP-ITEM
              CALL "JSON-GET-KEY" USING LP-ITEM LP-KEY 256
                LP-KEYLEN LP-JERR
              IF (LP-KEYLEN = 9 AND LP-KEY(1:9) = "subagents")
                 OR (LP-KEYLEN = 7 AND LP-KEY(1:7) = "helpers")
                 MOVE LP-ITEM TO LP-CHILD2
              ELSE
                 MOVE 1 TO LP-FAIL
                 MOVE SPACES TO LP-ERRBUF
                 STRING "invalid_tool_arguments: unknown field `"
                   LP-KEY(1:LP-KEYLEN) "`"
                   DELIMITED BY SIZE INTO LP-ERRBUF
                 END-STRING
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF LP-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF LP-CHILD2 = 0
              MOVE 1 TO LP-FAIL
              MOVE "invalid_tool_arguments: missing field `subagents`"
                TO LP-ERRBUF
              EXIT PARAGRAPH
           END-IF
           MOVE LP-CHILD2 TO LP-ARGS-NODE
           CALL "JSON-TYPE" USING LP-ARGS-NODE LP-TYPE
           IF LP-TYPE NOT = 2
              MOVE 1 TO LP-FAIL
              MOVE SPACES TO LP-ERRBUF
              STRING "invalid_tool_arguments: invalid type: expected "
                "a sequence" DELIMITED BY SIZE INTO LP-ERRBUF
              END-STRING
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-ARRAY-COUNT" USING LP-ARGS-NODE LP-CNT
           IF LP-CNT = 0 OR LP-CNT > 8
              MOVE 1 TO LP-FAIL
              MOVE "specify between 1 and 8 subagents" TO LP-ERRBUF
              EXIT PARAGRAPH
           END-IF
           MOVE LP-CNT TO LP-ARG-COUNT
           PERFORM VARYING LP-I FROM 1 BY 1 UNTIL LP-I > LP-CNT
              PERFORM LP-PARSE-ONE-ARG
              IF LP-FAIL = 1
                 EXIT PERFORM
              END-IF
           END-PERFORM.

       LP-PARSE-ONE-ARG.
           CALL "JSON-ARRAY-AT" USING LP-ARGS-NODE LP-I LP-ITEM
           CALL "JSON-TYPE" USING LP-ITEM LP-TYPE
           IF LP-TYPE NOT = 1
              MOVE 1 TO LP-FAIL
              MOVE "invalid_tool_arguments: expected an object"
                TO LP-ERRBUF
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO LP-A-NAME-PRESENT(LP-I)
           MOVE 0 TO LP-A-TASK-PRESENT(LP-I)
           MOVE 0 TO LP-A-ROLE-PRESENT(LP-I)
           MOVE 0 TO LP-A-MODEL-PRESENT(LP-I)
           MOVE 0 TO LP-A-EFFORT-PRESENT(LP-I)
           MOVE 0 TO LP-A-GIVE-COUNT(LP-I)
           MOVE 0 TO LP-A-CHANGES(LP-I)
           MOVE 0 TO LP-A-WEB-PRESENT(LP-I) LP-A-WEB(LP-I)
           MOVE 0 TO LP-A-SEARCH-PRESENT(LP-I) LP-A-SEARCH(LP-I)
           MOVE 0 TO LP-A-NAMELEN(LP-I)
           MOVE 0 TO LP-A-TASK-LEN(LP-I)
           MOVE 0 TO LP-A-ROLELEN(LP-I)
           MOVE 0 TO LP-A-MODELLEN(LP-I)
           MOVE 0 TO LP-A-EFFORTLEN(LP-I)
           CALL "JSON-OBJECT-COUNT" USING LP-ITEM LP-ARG-FIELD-COUNT
           PERFORM VARYING LP-J FROM 1 BY 1
              UNTIL LP-J > LP-ARG-FIELD-COUNT
              CALL "JSON-OBJECT-AT" USING LP-ITEM LP-J LP-CHILD
              CALL "JSON-GET-KEY" USING LP-CHILD LP-KEY 256
                LP-KEYLEN LP-JERR
              CALL "JSON-TYPE" USING LP-CHILD LP-TYPE
              EVALUATE TRUE
                 WHEN LP-KEYLEN = 4 AND LP-KEY(1:4) = "name"
                    IF LP-TYPE NOT = 3
                       PERFORM LP-ARG-TYPE-ERR
                       EXIT PERFORM
                    END-IF
                    CALL "JSON-GET-STRING" USING LP-CHILD LP-STR
                      1048576 LP-STRLEN LP-JERR
                    IF LP-JERR NOT = SPACES OR LP-STRLEN > 256
                       PERFORM LP-ARG-STRING-ERR
                       EXIT PERFORM
                    END-IF
                    MOVE 1 TO LP-A-NAME-PRESENT(LP-I)
                    MOVE LP-STRLEN TO LP-A-NAMELEN(LP-I)
                    IF LP-STRLEN > 0
                       MOVE LP-STR(1:LP-STRLEN)
                         TO LP-A-NAME(LP-I)(1:LP-STRLEN)
                    END-IF
                 WHEN LP-KEYLEN = 4 AND LP-KEY(1:4) = "task"
                    IF LP-TYPE NOT = 3
                       PERFORM LP-ARG-TYPE-ERR
                       EXIT PERFORM
                    END-IF
                    CALL "JSON-GET-STRING" USING LP-CHILD LP-STR
                      1048576 LP-STRLEN LP-JERR
                    IF LP-JERR NOT = SPACES
                       PERFORM LP-ARG-STRING-ERR
                       EXIT PERFORM
                    END-IF
                    IF LP-TASK-USED + LP-STRLEN > 4194304
                       MOVE 1 TO LP-FAIL
                       MOVE "resource_limit: subagent tasks too large"
                         TO LP-ERRBUF
                       EXIT PERFORM
                    END-IF
                    MOVE 1 TO LP-A-TASK-PRESENT(LP-I)
                    COMPUTE LP-A-TASK-OFF(LP-I) = LP-TASK-USED + 1
                    MOVE LP-STRLEN TO LP-A-TASK-LEN(LP-I)
                    IF LP-STRLEN > 0
                       MOVE LP-STR(1:LP-STRLEN)
                         TO LP-TASK-POOL(LP-A-TASK-OFF(LP-I):
                           LP-STRLEN)
                       ADD LP-STRLEN TO LP-TASK-USED
                    END-IF
                 WHEN LP-KEYLEN = 4 AND LP-KEY(1:4) = "role"
                    IF LP-TYPE = 7
                       MOVE 0 TO LP-A-ROLE-PRESENT(LP-I)
                    ELSE
                       IF LP-TYPE NOT = 3
                          PERFORM LP-ARG-TYPE-ERR
                          EXIT PERFORM
                       END-IF
                       CALL "JSON-GET-STRING" USING LP-CHILD LP-STR
                         1048576 LP-STRLEN LP-JERR
                       IF LP-JERR NOT = SPACES OR LP-STRLEN > 256
                          PERFORM LP-ARG-STRING-ERR
                          EXIT PERFORM
                       END-IF
                       MOVE 1 TO LP-A-ROLE-PRESENT(LP-I)
                       MOVE LP-STRLEN TO LP-A-ROLELEN(LP-I)
                       IF LP-STRLEN > 0
                          MOVE LP-STR(1:LP-STRLEN)
                            TO LP-A-ROLE(LP-I)(1:LP-STRLEN)
                       END-IF
                    END-IF
                 WHEN LP-KEYLEN = 5 AND LP-KEY(1:5) = "model"
                    IF LP-TYPE = 7
                       MOVE 0 TO LP-A-MODEL-PRESENT(LP-I)
                    ELSE
                       IF LP-TYPE NOT = 3
                          PERFORM LP-ARG-TYPE-ERR
                          EXIT PERFORM
                       END-IF
                       CALL "JSON-GET-STRING" USING LP-CHILD LP-STR
                         1048576 LP-STRLEN LP-JERR
                       IF LP-JERR NOT = SPACES OR LP-STRLEN > 256
                          PERFORM LP-ARG-STRING-ERR
                          EXIT PERFORM
                       END-IF
                       MOVE 1 TO LP-A-MODEL-PRESENT(LP-I)
                       MOVE LP-STRLEN TO LP-A-MODELLEN(LP-I)
                       IF LP-STRLEN > 0
                          MOVE LP-STR(1:LP-STRLEN)
                            TO LP-A-MODEL(LP-I)(1:LP-STRLEN)
                       END-IF
                    END-IF
                 WHEN LP-KEYLEN = 6 AND LP-KEY(1:6) = "effort"
                    IF LP-TYPE = 7
                       MOVE 0 TO LP-A-EFFORT-PRESENT(LP-I)
                    ELSE
                       IF LP-TYPE NOT = 3
                          PERFORM LP-ARG-TYPE-ERR
                          EXIT PERFORM
                       END-IF
                       CALL "JSON-GET-STRING" USING LP-CHILD LP-STR
                         1048576 LP-STRLEN LP-JERR
                       IF LP-JERR NOT = SPACES OR LP-STRLEN > 256
                          PERFORM LP-ARG-STRING-ERR
                          EXIT PERFORM
                       END-IF
                       MOVE 1 TO LP-A-EFFORT-PRESENT(LP-I)
                       MOVE LP-STRLEN TO LP-A-EFFORTLEN(LP-I)
                       IF LP-STRLEN > 0
                          MOVE LP-STR(1:LP-STRLEN)
                            TO LP-A-EFFORT(LP-I)(1:LP-STRLEN)
                       END-IF
                    END-IF
                 WHEN LP-KEYLEN = 4 AND LP-KEY(1:4) = "give"
                    IF LP-TYPE NOT = 2
                       MOVE 1 TO LP-FAIL
                       MOVE SPACES TO LP-ERRBUF
                       STRING "invalid_tool_arguments: give must be "
                         "a list" DELIMITED BY SIZE INTO LP-ERRBUF
                       END-STRING
                       EXIT PERFORM
                    END-IF
                    CALL "JSON-ARRAY-COUNT" USING LP-CHILD LP-GIVE-CNT
                    IF LP-GIVE-CNT > 16
                       MOVE 1 TO LP-FAIL
                       MOVE "resource_limit: too many give entries"
                         TO LP-ERRBUF
                       EXIT PERFORM
                    END-IF
                    MOVE LP-CHILD TO LP-GIVE-NODE
                    MOVE LP-GIVE-CNT TO LP-A-GIVE-COUNT(LP-I)
                    PERFORM VARYING LP-GIVE-J FROM 1 BY 1
                       UNTIL LP-GIVE-J > LP-GIVE-CNT
                       CALL "JSON-ARRAY-AT" USING LP-GIVE-NODE LP-GIVE-J
                         LP-CHILD
                       CALL "JSON-GET-STRING" USING LP-CHILD LP-STR
                         1048576 LP-STRLEN LP-JERR
                       IF LP-JERR NOT = SPACES OR LP-STRLEN > 256
                          PERFORM LP-ARG-STRING-ERR
                          EXIT PERFORM
                       END-IF
                       COMPUTE LP-N = (LP-I - 1) * 16 + LP-GIVE-J
                       MOVE LP-STRLEN TO LP-GV-LEN(LP-N)
                       IF LP-STRLEN > 0
                          MOVE LP-STR(1:LP-STRLEN)
                            TO LP-GV-TEXT(LP-N)(1:LP-STRLEN)
                       END-IF
                    END-PERFORM
                    IF LP-FAIL = 1
                       EXIT PERFORM
                    END-IF
                    MOVE LP-ITEM TO LP-CHILD
                 WHEN LP-KEYLEN = 7 AND LP-KEY(1:7) = "changes"
                    IF LP-TYPE = 7
                       MOVE 0 TO LP-A-CHANGES(LP-I)
                    ELSE
                       CALL "JSON-GET-BOOL" USING LP-CHILD LP-VAL LP-OK
                       IF LP-OK NOT = 1
                          PERFORM LP-ARG-TYPE-ERR
                          EXIT PERFORM
                       END-IF
                       MOVE LP-VAL TO LP-A-CHANGES(LP-I)
                    END-IF
                 WHEN LP-KEYLEN = 3 AND LP-KEY(1:3) = "web"
                    IF LP-TYPE = 7
                       MOVE 0 TO LP-A-WEB-PRESENT(LP-I)
                    ELSE
                       CALL "JSON-GET-BOOL" USING LP-CHILD LP-VAL LP-OK
                       IF LP-OK NOT = 1
                          PERFORM LP-ARG-TYPE-ERR
                          EXIT PERFORM
                       END-IF
                       MOVE 1 TO LP-A-WEB-PRESENT(LP-I)
                       MOVE LP-VAL TO LP-A-WEB(LP-I)
                    END-IF
                 WHEN LP-KEYLEN = 6 AND LP-KEY(1:6) = "search"
                    IF LP-TYPE = 7
                       MOVE 0 TO LP-A-SEARCH-PRESENT(LP-I)
                    ELSE
                       CALL "JSON-GET-BOOL" USING LP-CHILD LP-VAL LP-OK
                       IF LP-OK NOT = 1
                          PERFORM LP-ARG-TYPE-ERR
                          EXIT PERFORM
                       END-IF
                       MOVE 1 TO LP-A-SEARCH-PRESENT(LP-I)
                       MOVE LP-VAL TO LP-A-SEARCH(LP-I)
                    END-IF
                 WHEN OTHER
                    MOVE 1 TO LP-FAIL
                    MOVE SPACES TO LP-ERRBUF
                    STRING "invalid_tool_arguments: unknown field `"
                      LP-KEY(1:LP-KEYLEN) "`"
                      DELIMITED BY SIZE INTO LP-ERRBUF
                    END-STRING
                    EXIT PERFORM
              END-EVALUATE
           END-PERFORM
           IF LP-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF LP-A-NAME-PRESENT(LP-I) NOT = 1
              MOVE 1 TO LP-FAIL
              MOVE "invalid_tool_arguments: missing field `name`"
                TO LP-ERRBUF
              EXIT PARAGRAPH
           END-IF
           IF LP-A-TASK-PRESENT(LP-I) NOT = 1
              MOVE 1 TO LP-FAIL
              MOVE "invalid_tool_arguments: missing field `task`"
                TO LP-ERRBUF
              EXIT PARAGRAPH
           END-IF.

       LP-ARG-TYPE-ERR.
           MOVE 1 TO LP-FAIL
           MOVE SPACES TO LP-ERRBUF
           STRING "invalid_tool_arguments: invalid type: expected "
             "a string" DELIMITED BY SIZE INTO LP-ERRBUF
           END-STRING.

       LP-ARG-STRING-ERR.
           MOVE 1 TO LP-FAIL
           MOVE "invalid_tool_arguments: invalid string value"
             TO LP-ERRBUF.

       LP-CHECK-GLOBAL-RULES.
           IF LP-ARG-COUNT = 0 OR LP-ARG-COUNT > 8
              MOVE 1 TO LP-FAIL
              MOVE "specify between 1 and 8 subagents" TO LP-ERRBUF
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING LP-I FROM 1 BY 1
              UNTIL LP-I > LP-ARG-COUNT
              MOVE "name" TO LP-LIT
              MOVE 4 TO LP-LITLEN
              CALL "ROLE-CHECK-NAME" USING LP-LIT LP-LITLEN
                LP-A-NAME(LP-I) LP-A-NAMELEN(LP-I) LP-ERRBUF
              IF LP-ERRBUF NOT = SPACES
                 MOVE 1 TO LP-FAIL
                 EXIT PARAGRAPH
              END-IF
           END-PERFORM
           IF LP-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF LP-VIEW-PRESENT NOT = 1
              PERFORM VARYING LP-I FROM 1 BY 1
                 UNTIL LP-I > LP-ARG-COUNT
                 IF LP-A-WEB(LP-I) NOT = 1 AND
                    LP-A-SEARCH(LP-I) NOT = 1
                    MOVE 1 TO LP-FAIL
                    MOVE SPACES TO LP-ERRBUF
                    STRING 'role has no file access, so subagent "'
                      LP-A-NAME(LP-I)(1:LP-A-NAMELEN(LP-I))
                      '" must enable "search": true'
                      DELIMITED BY SIZE INTO LP-ERRBUF
                    END-STRING
                    EXIT PARAGRAPH
                 END-IF
              END-PERFORM
              IF LP-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
           END-IF
           IF LP-ARG-COUNT > 1
              PERFORM VARYING LP-I FROM 1 BY 1
                 UNTIL LP-I > LP-ARG-COUNT
                 IF LP-A-CHANGES(LP-I) = 1
                    MOVE 1 TO LP-FAIL
                    MOVE SPACES TO LP-ERRBUF
                    STRING "a writable subagent (""changes"": true) "
                      "must be dispatched alone"
                      DELIMITED BY SIZE INTO LP-ERRBUF
                    END-STRING
                    EXIT PARAGRAPH
                 END-IF
              END-PERFORM
              IF LP-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
           END-IF
           PERFORM VARYING LP-I FROM 1 BY 1
              UNTIL LP-I > LP-ARG-COUNT
              IF LP-A-CHANGES(LP-I) = 1 AND LP-VIEW-WRITES NOT = 1
                 MOVE 1 TO LP-FAIL
                 MOVE SPACES TO LP-ERRBUF
                 STRING "this role is read-only, so subagents cannot "
                   "modify files"
                   DELIMITED BY SIZE INTO LP-ERRBUF
                 END-STRING
                 EXIT PARAGRAPH
              END-IF
           END-PERFORM
           IF LP-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING LP-I FROM 1 BY 1
              UNTIL LP-I > LP-ARG-COUNT
              IF LP-A-WEB(LP-I) = 1
                 MOVE 1 TO LP-FAIL
                 MOVE SPACES TO LP-ERRBUF
                 STRING "this role does not allow web access "
                   '("web": true in role config)'
                   DELIMITED BY SIZE INTO LP-ERRBUF
                 END-STRING
                 EXIT PARAGRAPH
              END-IF
           END-PERFORM
           IF LP-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING LP-I FROM 1 BY 1
              UNTIL LP-I > LP-ARG-COUNT
              IF LP-A-SEARCH(LP-I) = 1
                 MOVE 1 TO LP-FAIL
                 MOVE SPACES TO LP-ERRBUF
                 STRING "this role does not allow web search "
                   '("search" in role config)'
                   DELIMITED BY SIZE INTO LP-ERRBUF
                 END-STRING
                 EXIT PARAGRAPH
              END-IF
           END-PERFORM
           IF LP-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING LP-I FROM 1 BY 1
              UNTIL LP-I > LP-ARG-COUNT
              IF (LP-A-WEB(LP-I) = 1 OR LP-A-SEARCH(LP-I) = 1) AND
                 LP-A-CHANGES(LP-I) = 1
                 MOVE 1 TO LP-FAIL
                 MOVE SPACES TO LP-ERRBUF
                 STRING "web and search subagents have no file access "
                   'and cannot set "changes": true'
                   DELIMITED BY SIZE INTO LP-ERRBUF
                 END-STRING
                 EXIT PARAGRAPH
              END-IF
           END-PERFORM
           IF LP-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF LP-LIM-REQ < 2
              MOVE 1 TO LP-FAIL
              MOVE LP-LIM-REQ TO LP-FMT-VAL
              PERFORM LP-BUILD-LOW-REQUEST-ERROR
              EXIT PARAGRAPH
           END-IF
           COMPUTE LP-VAL = LP-REQUESTS-IN / LP-ARG-COUNT
           IF LP-LIM-REQ < LP-VAL
              MOVE LP-LIM-REQ TO LP-VAL
           END-IF
           IF LP-VAL < 2
              MOVE 1 TO LP-FAIL
              MOVE LP-LIM-SUBREQ TO LP-FMT-VAL
              PERFORM LP-FMT-NUM
              MOVE SPACES TO LP-ERRBUF
              STRING "subagent request limit reached ("
                LP-FMT-S(1:LP-FMT-SLEN)
                " requests per turn, max_subagent_requests); continue "
                "without subagents"
                DELIMITED BY SIZE INTO LP-ERRBUF
              END-STRING
              EXIT PARAGRAPH
           END-IF
           MOVE LP-VAL TO LP-BASE-REQ
           COMPUTE LP-BASE-SECONDS = LP-LEFT-MS / 1000
           IF LP-BASE-SECONDS < 20
              MOVE 1 TO LP-FAIL
              MOVE SPACES TO LP-ERRBUF
              STRING "insufficient time remaining in this turn to "
                "start subagents; continue without them"
                DELIMITED BY SIZE INTO LP-ERRBUF
              END-STRING
              EXIT PARAGRAPH
           END-IF
           MOVE LP-LIM-CONC TO LP-BASE-CONC
           MOVE 0 TO LP-BASE-TOOL-PRESENT LP-BASE-TOOL
           MOVE LP-BASE-REQ TO LP-JOB-REQ
           MOVE LP-BASE-TOOL-PRESENT TO LP-JOB-TOOL-PRESENT
           MOVE LP-BASE-TOOL TO LP-JOB-TOOL
           MOVE LP-BASE-SECONDS TO LP-JOB-SECONDS
           MOVE LP-BASE-CONC TO LP-JOB-CONC.

       LP-READ-LEAD-THREAD.
           MOVE SPACES TO LP-REC-ERR
           CALL "JOURNAL-READ" USING LP-LEAD-DIR LP-LEAD-DIRLEN
             LP-REC-ERR LP-REC-TAILCODE LP-REC-TAILOFF LP-REC-TAILDET
           IF LP-REC-ERR NOT = SPACES
              MOVE 1 TO LP-FAIL
              MOVE LP-REC-ERR TO LP-ERRBUF
              EXIT PARAGRAPH
           END-IF
           IF LP-REC-TAILCODE NOT = 0
              MOVE 1 TO LP-FAIL
              MOVE "the last record is incomplete or corrupt"
                TO LP-ERRBUF
              EXIT PARAGRAPH
           END-IF
           CALL "JOURNAL-RECORD-COUNT" USING LP-REC-COUNT
           PERFORM VARYING LP-I FROM 1 BY 1
              UNTIL LP-I > LP-REC-COUNT
              CALL "JOURNAL-RECORD-KIND" USING LP-I LP-REC-KIND
              MOVE LP-I TO LP-CUR-REC
              IF LP-REC-KIND = 1
                 PERFORM LP-READ-LEAD-OPEN
              END-IF
              IF LP-REC-KIND = 2
                 PERFORM LP-READ-LEAD-TERMS
              END-IF
              IF LP-REC-KIND = 3
                 PERFORM LP-READ-LEAD-SAY
              END-IF
           END-PERFORM
           IF LP-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF LP-TERMS-FOUND NOT = 1
              MOVE 1 TO LP-FAIL
              MOVE "this thread has no recorded terms" TO LP-ERRBUF
              EXIT PARAGRAPH
           END-IF
           IF LP-LEAD-ROLELEN = 0
              MOVE 1 TO LP-FAIL
              MOVE "this thread has no role" TO LP-ERRBUF
           END-IF.

       LP-LOAD-RECORD.
           MOVE SPACES TO LP-REC-ERR
           MOVE 0 TO LP-PAYLOADLEN
           CALL "JOURNAL-RECORD-PAYLOAD" USING LP-CUR-REC LP-PAYLOAD
             4194304 LP-PAYLOADLEN LP-REC-ERR
           IF LP-REC-ERR NOT = SPACES
              MOVE 1 TO LP-FAIL
              MOVE "cannot read journal record" TO LP-ERRBUF
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO LP-JERR
           CALL "JSON-PARSE" USING LP-PAYLOAD LP-PAYLOADLEN
             LP-JROOT LP-JERR LP-JERRPOS
           IF LP-JROOT = 0
              MOVE 1 TO LP-FAIL
              MOVE "cannot parse journal record" TO LP-ERRBUF
           END-IF.

       LP-READ-LEAD-OPEN.
           PERFORM LP-LOAD-RECORD
           IF LP-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE "role" TO LP-JKEY
           MOVE 4 TO LP-JKEYLEN
           PERFORM LP-FIND-PAYLOAD
           IF LP-JCHILD > 0
              CALL "JSON-GET-STRING" USING LP-JCHILD LP-LEAD-ROLE
                256 LP-LEAD-ROLELEN LP-JERR
              IF LP-JERR NOT = SPACES
                 MOVE 0 TO LP-LEAD-ROLELEN
              END-IF
           END-IF.

       LP-READ-LEAD-TERMS.
           PERFORM LP-LOAD-RECORD
           IF LP-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO LP-TERMS-FOUND
           MOVE 0 TO LP-FOLDERLEN LP-LEAD-ROUTELEN
           MOVE 0 TO LP-LEAD-WRITES LP-LEAD-WEB LP-LEAD-SEARCH
           MOVE "folder" TO LP-JKEY
           MOVE 6 TO LP-JKEYLEN
           PERFORM LP-FIND-PAYLOAD
           IF LP-JCHILD > 0
              CALL "JSON-GET-STRING" USING LP-JCHILD LP-FOLDER
                4096 LP-FOLDERLEN LP-JERR
           END-IF
           MOVE "reads" TO LP-JKEY
           MOVE 5 TO LP-JKEYLEN
           PERFORM LP-FIND-PAYLOAD
           IF LP-JCHILD > 0
              CALL "JSON-ARRAY-COUNT" USING LP-JCHILD LP-LEAD-READS
           END-IF
           MOVE "writes" TO LP-JKEY
           MOVE 6 TO LP-JKEYLEN
           PERFORM LP-FIND-PAYLOAD
           IF LP-JCHILD > 0
              CALL "JSON-ARRAY-COUNT" USING LP-JCHILD LP-LEAD-WRITES
           END-IF
           MOVE "web" TO LP-JKEY
           MOVE 3 TO LP-JKEYLEN
           PERFORM LP-FIND-PAYLOAD
           IF LP-JCHILD > 0
              CALL "JSON-GET-BOOL" USING LP-JCHILD LP-JVAL LP-JOK
              IF LP-JOK = 1
                 MOVE LP-JVAL TO LP-LEAD-WEB
              END-IF
           END-IF
           MOVE "search" TO LP-JKEY
           MOVE 6 TO LP-JKEYLEN
           PERFORM LP-FIND-PAYLOAD
           IF LP-JCHILD > 0
              CALL "JSON-TYPE" USING LP-JCHILD LP-JTYPE
              IF LP-JTYPE NOT = 7
                 MOVE 1 TO LP-LEAD-SEARCH
              END-IF
           END-IF
           MOVE "route" TO LP-JKEY
           MOVE 5 TO LP-JKEYLEN
           PERFORM LP-FIND-PAYLOAD
           IF LP-JCHILD > 0
              CALL "JSON-TYPE" USING LP-JCHILD LP-JTYPE
              IF LP-JTYPE = 1
                 MOVE LP-JCHILD TO LP-JCHILD2
                 MOVE "name" TO LP-JKEY
                 MOVE 4 TO LP-JKEYLEN
                 CALL "JSON-FIND" USING LP-JCHILD2 LP-JKEY LP-JKEYLEN
                   LP-JCHILD
                 IF LP-JCHILD > 0
                    CALL "JSON-GET-STRING" USING LP-JCHILD
                      LP-LEAD-ROUTE 256 LP-LEAD-ROUTELEN LP-JERR
                 END-IF
              END-IF
           END-IF.

       LP-READ-LEAD-SAY.
           PERFORM LP-LOAD-RECORD
           IF LP-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE "text" TO LP-JKEY
           MOVE 4 TO LP-JKEYLEN
           PERFORM LP-FIND-PAYLOAD
           IF LP-JCHILD > 0
              CALL "JSON-GET-STRING" USING LP-JCHILD LP-USER-TEXT
                1048576 LP-USER-TEXTLEN LP-JERR
              IF LP-JERR = SPACES
                 MOVE 1 TO LP-USER-PRESENT
                 MOVE 0 TO LP-USER-PIPED-PRESENT LP-USER-PIPEDLEN
                 MOVE "piped" TO LP-JKEY
                 MOVE 5 TO LP-JKEYLEN
                 PERFORM LP-FIND-PAYLOAD
                 IF LP-JCHILD > 0
                    CALL "JSON-TYPE" USING LP-JCHILD LP-JTYPE
                    IF LP-JTYPE = 3
                       CALL "JSON-GET-STRING" USING LP-JCHILD
                         LP-USER-PIPED 1048576 LP-USER-PIPEDLEN
                         LP-JERR
                       IF LP-JERR = SPACES
                          MOVE 1 TO LP-USER-PIPED-PRESENT
                       END-IF
                    END-IF
                 END-IF
              END-IF
           END-IF.

       LP-BUILD-LOW-REQUEST-ERROR.
           PERFORM LP-FMT-NUM
           MOVE SPACES TO LP-ERRBUF
           MOVE 1 TO LP-PTR
           STRING "this role allows " LP-FMT-S(1:LP-FMT-SLEN)
             " request" DELIMITED BY SIZE INTO LP-ERRBUF
             WITH POINTER LP-PTR
           END-STRING
           IF LP-FMT-VAL NOT = 1
              STRING "s" DELIMITED BY SIZE INTO LP-ERRBUF
                WITH POINTER LP-PTR
              END-STRING
           END-IF
           STRING " per turn (max_requests), but a subagent requires "
             "at least 2" DELIMITED BY SIZE INTO LP-ERRBUF
             WITH POINTER LP-PTR
           END-STRING.

       LP-FMT-NUM.
           MOVE LP-FMT-VAL TO LP-FMT-D
           MOVE LP-FMT-D TO LP-FMT-X
           MOVE SPACES TO LP-FMT-S
           MOVE 0 TO LP-FMT-SLEN LP-FN
           PERFORM VARYING LP-FJ FROM 1 BY 1 UNTIL LP-FJ > 18
              IF LP-FN = 0
                 IF LP-FMT-X(LP-FJ:1) NOT = SPACE
                    ADD 1 TO LP-FN
                    MOVE LP-FMT-X(LP-FJ:1)
                      TO LP-FMT-S(LP-FN:1)
                 END-IF
              ELSE
                 ADD 1 TO LP-FN
                 MOVE LP-FMT-X(LP-FJ:1) TO LP-FMT-S(LP-FN:1)
              END-IF
           END-PERFORM
           IF LP-FN = 0
              MOVE "0" TO LP-FMT-S(1:1)
              MOVE 1 TO LP-FN
           END-IF
           MOVE LP-FN TO LP-FMT-SLEN.

       LP-PREPARE-JOBS.
           MOVE 0 TO LP-JOB-COUNT
           PERFORM VARYING LP-I FROM 1 BY 1
              UNTIL LP-I > LP-ARG-COUNT OR LP-FAIL = 1
              MOVE LP-I TO LP-SAVE-I
              PERFORM LP-PREPARE-ONE-JOB
              MOVE LP-SAVE-I TO LP-I
              IF LP-FAIL = 0
                 ADD 1 TO LP-JOB-COUNT
              END-IF
           END-PERFORM.

       LP-PREPARE-ONE-JOB.
           MOVE 0 TO LP-REQ-ROLE-PRESENT LP-REQ-ROUTE-PRESENT
           MOVE 0 TO LP-USES-WEB LP-USES-SEARCH LP-EXISTING
           MOVE 0 TO LP-JOB-ROUTE-PRESENT LP-JOB-ROUTE-EXPLICIT
           MOVE 0 TO LP-JOB-TOOL-PRESENT
           MOVE SPACES TO LP-REQ-ROLE LP-REQ-ROUTE LP-JOB-ROLE
           MOVE SPACES TO LP-JOB-ROUTE LP-CHOSEN-ROUTE
           MOVE LP-A-CHANGES(LP-I) TO LP-CHANGES
           IF LP-A-ROLE-PRESENT(LP-I) = 1 AND
              LP-A-ROLELEN(LP-I) > 0
              MOVE 1 TO LP-REQ-ROLE-PRESENT
              MOVE LP-A-ROLELEN(LP-I) TO LP-REQ-ROLELEN
              MOVE LP-A-ROLE(LP-I)(1:LP-A-ROLELEN(LP-I))
                TO LP-REQ-ROLE(1:LP-A-ROLELEN(LP-I))
           END-IF
           IF LP-A-MODEL-PRESENT(LP-I) = 1 AND
              LP-A-MODELLEN(LP-I) > 0
              MOVE 1 TO LP-REQ-ROUTE-PRESENT
              MOVE LP-A-MODELLEN(LP-I) TO LP-REQ-ROUTELEN
              MOVE LP-A-MODEL(LP-I)(1:LP-A-MODELLEN(LP-I))
                TO LP-REQ-ROUTE(1:LP-A-MODELLEN(LP-I))
           END-IF
           IF LP-BY-USER-IN = 1 AND LP-REQ-ROUTE-PRESENT = 1
              MOVE 1 TO LP-JOB-ROUTE-EXPLICIT
           END-IF
           IF LP-REQ-ROLE-PRESENT = 1
              MOVE "role" TO LP-LIT
              MOVE 4 TO LP-LITLEN
              CALL "ROLE-CHECK-NAME" USING LP-LIT LP-LITLEN
                LP-REQ-ROLE LP-REQ-ROLELEN LP-ERRBUF
              IF LP-ERRBUF NOT = SPACES
                 MOVE 1 TO LP-FAIL
                 EXIT PARAGRAPH
              END-IF
           END-IF
      * Reserved and duplicate names, empty tasks.
           IF LP-A-NAMELEN(LP-I) = 4 AND
              LP-A-NAME(LP-I)(1:4) = "user"
              MOVE 1 TO LP-FAIL
              MOVE SPACES TO LP-ERRBUF
              STRING 'subagent name "user" is reserved for the '
                'user''s message'
                DELIMITED BY SIZE INTO LP-ERRBUF
              END-STRING
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING LP-J FROM 1 BY 1
              UNTIL LP-J >= LP-I
              IF LP-J-NAMELEN(LP-J) = LP-A-NAMELEN(LP-I) AND
                 LP-J-NAME(LP-J)(1:LP-J-NAMELEN(LP-J)) =
                 LP-A-NAME(LP-I)(1:LP-A-NAMELEN(LP-I))
                 MOVE 1 TO LP-FAIL
                 MOVE SPACES TO LP-ERRBUF
                 STRING "duplicate subagent name """
                   LP-A-NAME(LP-I)(1:LP-A-NAMELEN(LP-I)) '"'
                   DELIMITED BY SIZE INTO LP-ERRBUF
                 END-STRING
                 EXIT PARAGRAPH
              END-IF
           END-PERFORM
           IF LP-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM LP-CHECK-TASK-NONEMPTY
           IF LP-FAIL = 1
              EXIT PARAGRAPH
           END-IF
      * Build subagent directory and check for an existing journal.
           IF LP-LEAD-DIRLEN + 9 + LP-A-NAMELEN(LP-I) > 4096
              MOVE 1 TO LP-FAIL
              MOVE "resource_limit: subagent path too long"
                TO LP-ERRBUF
              EXIT PARAGRAPH
           END-IF
           MOVE LP-LEAD-DIR(1:LP-LEAD-DIRLEN)
             TO LP-EXIST-DIR(1:LP-LEAD-DIRLEN)
           MOVE "/helpers/" TO LP-EXIST-DIR(LP-LEAD-DIRLEN + 1:9)
           COMPUTE LP-N = LP-LEAD-DIRLEN + 9
           MOVE LP-A-NAME(LP-I)(1:LP-A-NAMELEN(LP-I))
             TO LP-EXIST-DIR(LP-N + 1:LP-A-NAMELEN(LP-I))
           COMPUTE LP-EXIST-DIRLEN = LP-N + LP-A-NAMELEN(LP-I)
           MOVE LP-EXIST-DIR(1:LP-EXIST-DIRLEN)
             TO LP-EXIST-PATH(1:LP-EXIST-DIRLEN)
           STRING "/journal.hlog" DELIMITED BY SIZE
             INTO LP-EXIST-PATH(LP-EXIST-DIRLEN + 1:13)
           END-STRING
           COMPUTE LP-EXIST-PATHLEN = LP-EXIST-DIRLEN + 13
           CALL "sp_file_exists" USING LP-EXIST-PATH LP-EXIST-PATHLEN
             LP-EXISTS RETURNING LP-RC
           IF LP-RC = 0 AND LP-EXISTS = 1
              MOVE 1 TO LP-EXISTING
           END-IF
           MOVE LP-LEAD-ROLELEN TO LP-JOB-ROLELEN
           MOVE LP-LEAD-ROLE(1:LP-LEAD-ROLELEN)
             TO LP-JOB-ROLE(1:LP-LEAD-ROLELEN)
           MOVE LP-BASE-REQ TO LP-JOB-REQ
           MOVE LP-BASE-TOOL-PRESENT TO LP-JOB-TOOL-PRESENT
           MOVE LP-BASE-TOOL TO LP-JOB-TOOL
           MOVE LP-BASE-SECONDS TO LP-JOB-SECONDS
           MOVE LP-BASE-CONC TO LP-JOB-CONC
           IF LP-EXISTING = 1
              PERFORM LP-READ-EXISTING
              IF LP-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
              PERFORM LP-CONTINUATION
           ELSE
              PERFORM LP-NEW-JOB
           END-IF
           IF LP-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM LP-BUILD-GIVEN
           IF LP-FAIL = 1
              EXIT PARAGRAPH
           END-IF
      * Store the prepared job.
           MOVE LP-A-NAMELEN(LP-I) TO LP-J-NAMELEN(LP-I)
           IF LP-A-NAMELEN(LP-I) > 0
              MOVE LP-A-NAME(LP-I)(1:LP-A-NAMELEN(LP-I))
                TO LP-J-NAME(LP-I)(1:LP-A-NAMELEN(LP-I))
           END-IF
           MOVE LP-A-TASK-OFF(LP-I) TO LP-J-TASK-OFF(LP-I)
           MOVE LP-A-TASK-LEN(LP-I) TO LP-J-TASK-LEN(LP-I)
           MOVE LP-JOB-ROLELEN TO LP-J-ROLELEN(LP-I)
           IF LP-JOB-ROLELEN > 0
              MOVE LP-JOB-ROLE(1:LP-JOB-ROLELEN)
                TO LP-J-ROLE(LP-I)(1:LP-JOB-ROLELEN)
           END-IF
           MOVE LP-LEAD-ROLELEN TO LP-J-LEAD-ROLELEN(LP-I)
           IF LP-LEAD-ROLELEN > 0
              MOVE LP-LEAD-ROLE(1:LP-LEAD-ROLELEN)
                TO LP-J-LEAD-ROLE(LP-I)(1:LP-LEAD-ROLELEN)
           END-IF
           MOVE LP-GIVEN-PRESENT TO LP-J-GIVEN-PRESENT(LP-I)
           IF LP-GIVEN-PRESENT = 1
              MOVE LP-GIVEN-USED TO LP-J-GIVEN-OFF(LP-I)
              ADD 1 TO LP-J-GIVEN-OFF(LP-I)
              MOVE LP-GIVENLEN TO LP-J-GIVEN-LEN(LP-I)
              IF LP-GIVEN-USED + LP-GIVENLEN > 4194304
                 MOVE 1 TO LP-FAIL
                 MOVE "resource_limit: quoted material too large"
                   TO LP-ERRBUF
                 EXIT PARAGRAPH
              END-IF
              MOVE LP-GIVEN(1:LP-GIVENLEN)
                TO LP-GIVEN-POOL(LP-J-GIVEN-OFF(LP-I):LP-GIVENLEN)
              ADD LP-GIVENLEN TO LP-GIVEN-USED
           END-IF
           MOVE LP-JOB-ROUTE-PRESENT TO LP-J-ROUTE-PRESENT(LP-I)
           MOVE LP-JOB-ROUTELEN TO LP-J-ROUTELEN(LP-I)
           IF LP-JOB-ROUTELEN > 0
              MOVE LP-JOB-ROUTE(1:LP-JOB-ROUTELEN)
                TO LP-J-ROUTE(LP-I)(1:LP-JOB-ROUTELEN)
           END-IF
           MOVE 0 TO LP-J-EFFORT-PRESENT(LP-I)
           IF LP-A-EFFORT-PRESENT(LP-I) = 1 AND
              LP-A-EFFORTLEN(LP-I) > 0
              MOVE 1 TO LP-J-EFFORT-PRESENT(LP-I)
              MOVE LP-A-EFFORTLEN(LP-I) TO LP-J-EFFORTLEN(LP-I)
              MOVE LP-A-EFFORT(LP-I)(1:LP-A-EFFORTLEN(LP-I))
                TO LP-J-EFFORT(LP-I)(1:LP-A-EFFORTLEN(LP-I))
           ELSE
              MOVE 0 TO LP-J-EFFORTLEN(LP-I)
           END-IF
           MOVE LP-CHANGES TO LP-J-CHANGES(LP-I)
           MOVE LP-JOB-REQ TO LP-J-REQUESTS(LP-I)
           MOVE LP-JOB-TOOL-PRESENT TO LP-J-TOOL-PRESENT(LP-I)
           MOVE LP-JOB-TOOL TO LP-J-TOOL(LP-I)
           MOVE LP-JOB-CONC TO LP-J-CONC(LP-I)
           MOVE LP-JOB-SECONDS TO LP-J-SECONDS(LP-I)
           MOVE LP-JOB-ROUTE-EXPLICIT TO LP-J-ROUTE-EXPLICIT(LP-I).

       LP-CHECK-TASK-NONEMPTY.
           MOVE 0 TO LP-TASK-TRIM-START
           MOVE LP-A-TASK-OFF(LP-I) TO LP-PTR
           MOVE LP-A-TASK-LEN(LP-I) TO LP-N
           MOVE 0 TO LP-K
           PERFORM VARYING LP-J FROM 1 BY 1 UNTIL LP-J > LP-N
              MOVE LP-TASK-POOL(LP-PTR + LP-J - 1:1) TO LP-STR(1:1)
              IF LP-STR(1:1) NOT = SPACE AND
                 LP-STR(1:1) NOT = X"09" AND
                 LP-STR(1:1) NOT = X"0A" AND
                 LP-STR(1:1) NOT = X"0D" AND
                 LP-STR(1:1) NOT = X"0C" AND
                 LP-STR(1:1) NOT = X"0B"
                 MOVE 1 TO LP-K
              END-IF
           END-PERFORM
           IF LP-K = 0
              MOVE 1 TO LP-FAIL
              MOVE SPACES TO LP-ERRBUF
              STRING 'subagent "'
                LP-A-NAME(LP-I)(1:LP-A-NAMELEN(LP-I))
                '" has an empty task'
                DELIMITED BY SIZE INTO LP-ERRBUF
              END-STRING
           END-IF.

       LP-READ-EXISTING.
           MOVE 0 TO LP-EXIST-ROLELEN LP-EXIST-ROUTELEN
           MOVE 0 TO LP-EXIST-WRITES LP-EXIST-WEB LP-EXIST-SEARCH
           MOVE 0 TO LP-EXIST-TERMS
           MOVE SPACES TO LP-EXIST-ROLE LP-EXIST-ROUTE
           MOVE SPACES TO LP-REC-ERR
           CALL "JOURNAL-READ" USING LP-EXIST-DIR LP-EXIST-DIRLEN
             LP-REC-ERR LP-REC-TAILCODE LP-REC-TAILOFF LP-REC-TAILDET
           IF LP-REC-ERR NOT = SPACES
              MOVE 1 TO LP-FAIL
              MOVE LP-REC-ERR TO LP-ERRBUF
              EXIT PARAGRAPH
           END-IF
           IF LP-REC-TAILCODE NOT = 0
              MOVE 1 TO LP-FAIL
              MOVE "the last record is incomplete or corrupt"
                TO LP-ERRBUF
              EXIT PARAGRAPH
           END-IF
           CALL "JOURNAL-RECORD-COUNT" USING LP-REC-COUNT
           PERFORM VARYING LP-J FROM 1 BY 1 UNTIL LP-J > LP-REC-COUNT
              CALL "JOURNAL-RECORD-KIND" USING LP-J LP-REC-KIND
              MOVE LP-J TO LP-CUR-REC
              IF LP-REC-KIND = 1
                 PERFORM LP-LOAD-RECORD
                 IF LP-FAIL = 1
                    EXIT PARAGRAPH
                 END-IF
                 MOVE "role" TO LP-JKEY
                 MOVE 4 TO LP-JKEYLEN
                 PERFORM LP-FIND-PAYLOAD
                 IF LP-JCHILD > 0
                    CALL "JSON-GET-STRING" USING LP-JCHILD
                      LP-EXIST-ROLE 256 LP-EXIST-ROLELEN LP-JERR
                    IF LP-JERR NOT = SPACES
                       MOVE 0 TO LP-EXIST-ROLELEN
                    END-IF
                 END-IF
              END-IF
              IF LP-REC-KIND = 2
                 PERFORM LP-LOAD-RECORD
                 IF LP-FAIL = 1
                    EXIT PARAGRAPH
                 END-IF
                 MOVE 1 TO LP-EXIST-TERMS
                 MOVE 0 TO LP-EXIST-ROUTELEN LP-EXIST-WRITES
                 MOVE 0 TO LP-EXIST-WEB LP-EXIST-SEARCH
                 MOVE "writes" TO LP-JKEY
                 MOVE 6 TO LP-JKEYLEN
                 PERFORM LP-FIND-PAYLOAD
                 IF LP-JCHILD > 0
                    CALL "JSON-ARRAY-COUNT" USING LP-JCHILD
                      LP-EXIST-WRITES
                 END-IF
                 MOVE "web" TO LP-JKEY
                 MOVE 3 TO LP-JKEYLEN
                 PERFORM LP-FIND-PAYLOAD
                 IF LP-JCHILD > 0
                    CALL "JSON-GET-BOOL" USING LP-JCHILD LP-JVAL LP-JOK
                    IF LP-JOK = 1
                       MOVE LP-JVAL TO LP-EXIST-WEB
                    END-IF
                 END-IF
                 MOVE "search" TO LP-JKEY
                 MOVE 6 TO LP-JKEYLEN
                 PERFORM LP-FIND-PAYLOAD
                 IF LP-JCHILD > 0
                    CALL "JSON-TYPE" USING LP-JCHILD LP-JTYPE
                    IF LP-JTYPE NOT = 7
                       MOVE 1 TO LP-EXIST-SEARCH
                    END-IF
                 END-IF
                 MOVE "route" TO LP-JKEY
                 MOVE 5 TO LP-JKEYLEN
                 PERFORM LP-FIND-PAYLOAD
                 IF LP-JCHILD > 0
                    CALL "JSON-TYPE" USING LP-JCHILD LP-JTYPE
                    IF LP-JTYPE = 1
                       MOVE LP-JCHILD TO LP-JCHILD2
                       MOVE "name" TO LP-JKEY
                       MOVE 4 TO LP-JKEYLEN
                       CALL "JSON-FIND" USING LP-JCHILD2 LP-JKEY
                         LP-JKEYLEN LP-JCHILD
                       IF LP-JCHILD > 0
                          CALL "JSON-GET-STRING" USING LP-JCHILD
                            LP-EXIST-ROUTE 256 LP-EXIST-ROUTELEN
                            LP-JERR
                       END-IF
                    END-IF
                 END-IF
              END-IF
           END-PERFORM.

       LP-CONTINUATION.
           IF LP-EXIST-TERMS NOT = 1
              MOVE 1 TO LP-FAIL
              MOVE SPACES TO LP-ERRBUF
              STRING 'subagent "'
                LP-A-NAME(LP-I)(1:LP-A-NAMELEN(LP-I))
                '" has no recorded terms and cannot continue'
                DELIMITED BY SIZE INTO LP-ERRBUF
              END-STRING
              EXIT PARAGRAPH
           END-IF
           IF LP-EXIST-ROLELEN > 0
              MOVE LP-EXIST-ROLELEN TO LP-JOB-ROLELEN
              MOVE LP-EXIST-ROLE(1:LP-EXIST-ROLELEN)
                TO LP-JOB-ROLE(1:LP-EXIST-ROLELEN)
           ELSE
              MOVE LP-LEAD-ROLELEN TO LP-JOB-ROLELEN
              MOVE LP-LEAD-ROLE(1:LP-LEAD-ROLELEN)
                TO LP-JOB-ROLE(1:LP-LEAD-ROLELEN)
           END-IF
           IF LP-REQ-ROLE-PRESENT = 1
              IF LP-REQ-ROLELEN NOT = LP-JOB-ROLELEN OR
                 LP-REQ-ROLE(1:LP-REQ-ROLELEN) NOT =
                 LP-JOB-ROLE(1:LP-JOB-ROLELEN)
                 MOVE 1 TO LP-FAIL
                 MOVE SPACES TO LP-ERRBUF
                 STRING 'subagent "'
                   LP-A-NAME(LP-I)(1:LP-A-NAMELEN(LP-I))
                   '" uses role "' LP-JOB-ROLE(1:LP-JOB-ROLELEN)
                   '"; existing threads retain their role, so use a '
                   'new subagent name'
                   DELIMITED BY SIZE INTO LP-ERRBUF
                 END-STRING
                 EXIT PARAGRAPH
              END-IF
           END-IF
           MOVE LP-EXIST-ROUTELEN TO LP-TEMP-ROUTELEN
           MOVE LP-EXIST-ROUTE(1:LP-EXIST-ROUTELEN)
             TO LP-TEMP-ROUTE(1:LP-EXIST-ROUTELEN)
           IF LP-JOB-ROLELEN NOT = LP-LEAD-ROLELEN OR
              LP-JOB-ROLE(1:LP-JOB-ROLELEN) NOT =
              LP-LEAD-ROLE(1:LP-LEAD-ROLELEN)
              MOVE LP-JOB-ROLELEN TO LP-SPEC-NAMELEN
              MOVE LP-JOB-ROLE(1:LP-JOB-ROLELEN)
                TO LP-SPEC-NAME(1:LP-JOB-ROLELEN)
              PERFORM LP-OPEN-SPEC-ROLE
              IF LP-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
              IF LP-SP-FROMLEN = 7 AND LP-SP-FROM(1:7) = "project"
                 PERFORM LP-PROJECT-OPTIN
                 IF LP-OPTIN-OK NOT = 1
                    MOVE 1 TO LP-FAIL
                    MOVE SPACES TO LP-ERRBUF
                    STRING "project_role_not_opted_in: project role """
                      LP-JOB-ROLE(1:LP-JOB-ROLELEN)
                      '" requires explicit user opt-in in '
                      'allow_project_roles'
                      DELIMITED BY SIZE INTO LP-ERRBUF
                    END-STRING
                    EXIT PARAGRAPH
                 END-IF
              END-IF
              MOVE 0 TO LP-ROUTE-FOUND
              PERFORM VARYING LP-J FROM 1 BY 1
                 UNTIL LP-J > LP-SP-ROUTE-COUNT OR LP-ROUTE-FOUND = 1
                 IF LP-SR-LEN(LP-J) = LP-TEMP-ROUTELEN AND
                    LP-SR-TEXT(LP-J)(1:LP-SR-LEN(LP-J)) =
                    LP-TEMP-ROUTE(1:LP-TEMP-ROUTELEN)
                    MOVE 1 TO LP-ROUTE-FOUND
                 END-IF
              END-PERFORM
              IF LP-ROUTE-FOUND = 0
                 MOVE 1 TO LP-FAIL
                 MOVE SPACES TO LP-ERRBUF
                 STRING 'subagent "'
                   LP-A-NAME(LP-I)(1:LP-A-NAMELEN(LP-I))
                   '" uses route "' LP-TEMP-ROUTE(1:LP-TEMP-ROUTELEN)
                   '", which is no longer allowed for subagents; use '
                   'a new subagent name'
                   DELIMITED BY SIZE INTO LP-ERRBUF
                 END-STRING
                 EXIT PARAGRAPH
              END-IF
              IF LP-SP-LIM-REQ < LP-JOB-REQ
                 MOVE LP-SP-LIM-REQ TO LP-JOB-REQ
              END-IF
              MOVE LP-LIM-TOOL TO LP-JOB-TOOL
              IF LP-SP-LIM-TOOL < LP-JOB-TOOL
                 MOVE LP-SP-LIM-TOOL TO LP-JOB-TOOL
              END-IF
              MOVE 1 TO LP-JOB-TOOL-PRESENT
              IF LP-SP-LIM-WALL < LP-JOB-SECONDS
                 MOVE LP-SP-LIM-WALL TO LP-JOB-SECONDS
              END-IF
              IF LP-SP-LIM-CONC < LP-JOB-CONC
                 MOVE LP-SP-LIM-CONC TO LP-JOB-CONC
              END-IF
           END-IF
           IF LP-REQ-ROUTE-PRESENT = 1
              IF LP-REQ-ROUTELEN NOT = LP-TEMP-ROUTELEN OR
                 LP-REQ-ROUTE(1:LP-REQ-ROUTELEN) NOT =
                 LP-TEMP-ROUTE(1:LP-TEMP-ROUTELEN)
                 MOVE 1 TO LP-FAIL
                 MOVE SPACES TO LP-ERRBUF
                 STRING 'subagent "'
                   LP-A-NAME(LP-I)(1:LP-A-NAMELEN(LP-I))
                   '" uses route "' LP-TEMP-ROUTE(1:LP-TEMP-ROUTELEN)
                   '"; use a new subagent name to select a different '
                   'model'
                   DELIMITED BY SIZE INTO LP-ERRBUF
                 END-STRING
                 EXIT PARAGRAPH
              END-IF
           END-IF
           IF LP-EXIST-WEB = 1 OR LP-EXIST-SEARCH = 1
              MOVE 1 TO LP-FAIL
              MOVE SPACES TO LP-ERRBUF
              STRING 'subagent "'
                LP-A-NAME(LP-I)(1:LP-A-NAMELEN(LP-I))
                '" is configured for an online mode; use a new '
                'subagent name for different access'
                DELIMITED BY SIZE INTO LP-ERRBUF
              END-STRING
              EXIT PARAGRAPH
           END-IF
           IF (LP-CHANGES = 1 AND LP-EXIST-WRITES = 0) OR
              (LP-CHANGES = 0 AND LP-EXIST-WRITES > 0)
              MOVE 1 TO LP-FAIL
              MOVE SPACES TO LP-ERRBUF
              IF LP-CHANGES = 1
                 STRING 'subagent "'
                   LP-A-NAME(LP-I)(1:LP-A-NAMELEN(LP-I))
                   '" is read-only; use a new subagent name to '
                   'change write access'
                   DELIMITED BY SIZE INTO LP-ERRBUF
                 END-STRING
              ELSE
                 STRING 'subagent "'
                   LP-A-NAME(LP-I)(1:LP-A-NAMELEN(LP-I))
                   '" is writable; use a new subagent name to '
                   'change write access'
                   DELIMITED BY SIZE INTO LP-ERRBUF
                 END-STRING
              END-IF
              EXIT PARAGRAPH
           END-IF
           PERFORM LP-PARENT-ROUTE-ALLOWED
           IF LP-PARENT-ROUTE-PRESENT = 0
              MOVE 1 TO LP-FAIL
              MOVE SPACES TO LP-ERRBUF
              STRING 'subagent "'
                LP-A-NAME(LP-I)(1:LP-A-NAMELEN(LP-I))
                '" uses route "' LP-TEMP-ROUTE(1:LP-TEMP-ROUTELEN)
                '", which is no longer allowed for subagents; use a '
                'new subagent name'
                DELIMITED BY SIZE INTO LP-ERRBUF
              END-STRING
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO LP-JOB-ROUTE-PRESENT.

       LP-NEW-JOB.
           IF LP-REQ-ROLE-PRESENT = 1
              PERFORM LP-NEW-SPECIALIST
           ELSE
              PERFORM LP-NEW-SAME-ROLE
           END-IF.

       LP-NEW-SAME-ROLE.
           IF LP-REQ-ROUTE-PRESENT = 1
              MOVE LP-REQ-ROUTE(1:LP-REQ-ROUTELEN)
                TO LP-TEMP-ROUTE(1:LP-REQ-ROUTELEN)
              MOVE LP-REQ-ROUTELEN TO LP-TEMP-ROUTELEN
              PERFORM LP-PARENT-ROUTE-ALLOWED
              IF LP-PARENT-ROUTE-PRESENT = 0
                 MOVE 1 TO LP-FAIL
                 MOVE SPACES TO LP-ERRBUF
                 STRING 'route "'
                   LP-REQ-ROUTE(1:LP-REQ-ROUTELEN)
                   '" is not available for subagents; available '
                   'routes: '
                   DELIMITED BY SIZE INTO LP-ERRBUF
                 END-STRING
                 PERFORM LP-APPEND-OFFER-ROUTES
                 EXIT PARAGRAPH
              END-IF
              MOVE 1 TO LP-JOB-ROUTE-PRESENT
              MOVE LP-REQ-ROUTELEN TO LP-JOB-ROUTELEN
              MOVE LP-REQ-ROUTE(1:LP-REQ-ROUTELEN)
                TO LP-JOB-ROUTE(1:LP-REQ-ROUTELEN)
              EXIT PARAGRAPH
           END-IF
      * Lead's own route must be offered for subagents.
           MOVE LP-LEAD-ROUTELEN TO LP-TEMP-ROUTELEN
           MOVE LP-LEAD-ROUTE(1:LP-LEAD-ROUTELEN)
             TO LP-TEMP-ROUTE(1:LP-LEAD-ROUTELEN)
           PERFORM LP-PARENT-ROUTE-ALLOWED
           IF LP-PARENT-ROUTE-PRESENT = 1
              MOVE 1 TO LP-JOB-ROUTE-PRESENT
              MOVE LP-LEAD-ROUTELEN TO LP-JOB-ROUTELEN
              MOVE LP-LEAD-ROUTE(1:LP-LEAD-ROUTELEN)
                TO LP-JOB-ROUTE(1:LP-LEAD-ROUTELEN)
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO LP-FAIL
           MOVE SPACES TO LP-ERRBUF
           STRING 'subagent "'
             LP-A-NAME(LP-I)(1:LP-A-NAMELEN(LP-I))
             '" omitted "model" and the lead''s route "'
             LP-LEAD-ROUTE(1:LP-LEAD-ROUTELEN)
             '" is not allowed for subagents; specify one of: '
             DELIMITED BY SIZE INTO LP-ERRBUF
           END-STRING
           PERFORM LP-APPEND-OFFER-ROUTES.

       LP-NEW-SPECIALIST.
           MOVE LP-REQ-ROLELEN TO LP-SPEC-NAMELEN
           MOVE LP-REQ-ROLE(1:LP-REQ-ROLELEN)
             TO LP-SPEC-NAME(1:LP-REQ-ROLELEN)
           IF LP-BY-USER-IN NOT = 1
              IF LP-AUTO NOT = 1
                 MOVE 1 TO LP-FAIL
                 MOVE SPACES TO LP-ERRBUF
                 STRING "role_selection_disabled: automatic "
                   "specialist role selection is disabled for this role"
                   DELIMITED BY SIZE INTO LP-ERRBUF
                 END-STRING
                 EXIT PARAGRAPH
              END-IF
              MOVE 0 TO LP-OK
              PERFORM VARYING LP-J FROM 1 BY 1
                 UNTIL LP-J > LP-DEL-COUNT OR LP-OK = 1
                 IF LP-DL-LEN(LP-J) = LP-REQ-ROLELEN AND
                    LP-DL-TEXT(LP-J)(1:LP-DL-LEN(LP-J)) =
                    LP-REQ-ROLE(1:LP-REQ-ROLELEN)
                    MOVE 1 TO LP-OK
                 END-IF
              END-PERFORM
              IF LP-OK = 0
                 MOVE 1 TO LP-FAIL
                 MOVE SPACES TO LP-ERRBUF
                 STRING "role_not_allowed: role """
                   LP-REQ-ROLE(1:LP-REQ-ROLELEN)
                   '" is not allowed for delegation'
                   DELIMITED BY SIZE INTO LP-ERRBUF
                 END-STRING
                 IF LP-SPEC-COUNT = 0
                    MOVE SPACES TO LP-LIT
                    MOVE " by this role" TO LP-LIT
                    PERFORM LP-APPEND-ERR-LIT
                 END-IF
                 IF LP-SPEC-COUNT > 0
                    MOVE SPACES TO LP-LIT
                    MOVE 1 TO LP-PTR
                    STRING "; allowed specialist roles: "
                      DELIMITED BY SIZE INTO LP-LIT
                      WITH POINTER LP-PTR
                    END-STRING
                    PERFORM VARYING LP-J FROM 1 BY 1
                       UNTIL LP-J > LP-SPEC-COUNT
                       IF LP-J > 1
                          STRING ", " DELIMITED BY SIZE
                            INTO LP-LIT WITH POINTER LP-PTR
                          END-STRING
                       END-IF
                       IF LP-SP-ROLELEN(LP-J) > 0
                          STRING LP-SP-ROLE(LP-J)
                            (1:LP-SP-ROLELEN(LP-J))
                            DELIMITED BY SIZE INTO LP-LIT
                            WITH POINTER LP-PTR
                          END-STRING
                       END-IF
                    END-PERFORM
                    PERFORM LP-APPEND-ERR-LIT
                 END-IF
                 EXIT PARAGRAPH
              END-IF
           END-IF
           IF LP-CONFIG-DIRLEN = 0
              MOVE 1 TO LP-FAIL
              MOVE "configuration directory is unavailable" TO LP-ERRBUF
              EXIT PARAGRAPH
           END-IF
           PERFORM LP-OPEN-SPEC-ROLE
           IF LP-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF LP-SP-FROMLEN = 7 AND LP-SP-FROM(1:7) = "project"
              PERFORM LP-PROJECT-OPTIN
              IF LP-OPTIN-OK NOT = 1
                 MOVE 1 TO LP-FAIL
                 MOVE SPACES TO LP-ERRBUF
                 STRING "project_role_not_opted_in: project role """
                   LP-REQ-ROLE(1:LP-REQ-ROLELEN)
                   '" requires explicit user opt-in in '
                   'allow_project_roles'
                   DELIMITED BY SIZE INTO LP-ERRBUF
                 END-STRING
                 EXIT PARAGRAPH
              END-IF
           END-IF
           IF LP-SP-VIEW-PRESENT NOT = 1
              MOVE 1 TO LP-FAIL
              MOVE SPACES TO LP-ERRBUF
              STRING 'specialist role "'
                LP-REQ-ROLE(1:LP-REQ-ROLELEN)
                '" has no file access'
                DELIMITED BY SIZE INTO LP-ERRBUF
              END-STRING
              EXIT PARAGRAPH
           END-IF
           IF LP-CHANGES = 1 AND LP-SP-WRITE-COUNT = 0
              MOVE 1 TO LP-FAIL
              MOVE SPACES TO LP-ERRBUF
              STRING 'specialist role "'
                LP-REQ-ROLE(1:LP-REQ-ROLELEN)
                '" is read-only and cannot modify files'
                DELIMITED BY SIZE INTO LP-ERRBUF
              END-STRING
              EXIT PARAGRAPH
           END-IF
      * Route intersection.
           PERFORM LP-LOAD-PARENT-ROUTES
           IF LP-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO LP-ELIG-COUNT
           MOVE 0 TO LP-DEFAULT-ROUTE-PRESENT
           IF LP-SP-PREF-PRESENT = 1
              MOVE 1 TO LP-DEFAULT-ROUTE-PRESENT
              MOVE LP-SP-PREFLEN TO LP-DEFAULT-ROUTELEN
              MOVE LP-SP-PREF(1:LP-SP-PREFLEN)
                TO LP-DEFAULT-ROUTE(1:LP-SP-PREFLEN)
           ELSE
              IF LP-SP-ROUTE-COUNT > 0
                 MOVE 1 TO LP-DEFAULT-ROUTE-PRESENT
                 MOVE LP-SR-LEN(1) TO LP-DEFAULT-ROUTELEN
                 MOVE LP-SR-TEXT(1)(1:LP-SR-LEN(1))
                   TO LP-DEFAULT-ROUTE(1:LP-SR-LEN(1))
              END-IF
           END-IF
           IF LP-DEFAULT-ROUTE-PRESENT = 1
              PERFORM LP-ADD-ELIGIBLE-DEFAULT
           END-IF
           PERFORM VARYING LP-RI-J FROM 1 BY 1
              UNTIL LP-RI-J > LP-SP-ROUTE-COUNT
              MOVE LP-SR-TEXT(LP-RI-J)(1:LP-SR-LEN(LP-RI-J))
                TO LP-TEMP-ROUTE(1:LP-SR-LEN(LP-RI-J))
              MOVE LP-SR-LEN(LP-RI-J) TO LP-TEMP-ROUTELEN
              PERFORM LP-ADD-ELIGIBLE-ROUTE
           END-PERFORM
           IF LP-ELIG-COUNT = 0
              MOVE 1 TO LP-FAIL
              MOVE SPACES TO LP-ERRBUF
              STRING 'specialist role "'
                LP-REQ-ROLE(1:LP-REQ-ROLELEN)
                '" shares no allowed subagent routes with this lead'
                DELIMITED BY SIZE INTO LP-ERRBUF
              END-STRING
              EXIT PARAGRAPH
           END-IF
           IF LP-REQ-ROUTE-PRESENT = 1
              MOVE 0 TO LP-ROUTE-FOUND
              PERFORM VARYING LP-J FROM 1 BY 1
                 UNTIL LP-J > LP-ELIG-COUNT OR LP-ROUTE-FOUND = 1
                 IF LP-EL-LEN(LP-J) = LP-REQ-ROUTELEN AND
                    LP-EL-TEXT(LP-J)(1:LP-EL-LEN(LP-J)) =
                    LP-REQ-ROUTE(1:LP-REQ-ROUTELEN)
                    MOVE 1 TO LP-ROUTE-FOUND
                 END-IF
              END-PERFORM
              IF LP-ROUTE-FOUND = 0
                 MOVE 1 TO LP-FAIL
                 MOVE SPACES TO LP-ERRBUF
                 STRING 'route "'
                   LP-REQ-ROUTE(1:LP-REQ-ROUTELEN)
                   '" is not permitted by both the lead and specialist '
                   'role "' LP-REQ-ROLE(1:LP-REQ-ROLELEN)
                   '"; eligible routes: '
                   DELIMITED BY SIZE INTO LP-ERRBUF
                 END-STRING
                 PERFORM LP-APPEND-ELIGIBLE-ROUTES
                 EXIT PARAGRAPH
              END-IF
              MOVE LP-REQ-ROUTELEN TO LP-CHOSEN-ROUTELEN
              MOVE LP-REQ-ROUTE(1:LP-REQ-ROUTELEN)
                TO LP-CHOSEN-ROUTE(1:LP-REQ-ROUTELEN)
           ELSE
              MOVE 0 TO LP-CHOSEN-ROUTELEN
              IF LP-SP-PREF-PRESENT = 1
                 MOVE 0 TO LP-ROUTE-FOUND
                 PERFORM VARYING LP-J FROM 1 BY 1
                    UNTIL LP-J > LP-ELIG-COUNT OR LP-ROUTE-FOUND = 1
                    IF LP-EL-LEN(LP-J) = LP-SP-PREFLEN AND
                       LP-EL-TEXT(LP-J)(1:LP-EL-LEN(LP-J)) =
                       LP-SP-PREF(1:LP-SP-PREFLEN)
                       MOVE 1 TO LP-ROUTE-FOUND
                    END-IF
                 END-PERFORM
                 IF LP-ROUTE-FOUND = 1
                    MOVE LP-SP-PREFLEN TO LP-CHOSEN-ROUTELEN
                    MOVE LP-SP-PREF(1:LP-SP-PREFLEN)
                      TO LP-CHOSEN-ROUTE(1:LP-SP-PREFLEN)
                 END-IF
              END-IF
              IF LP-CHOSEN-ROUTELEN = 0
                 MOVE 0 TO LP-ROUTE-FOUND
                 PERFORM VARYING LP-J FROM 1 BY 1
                    UNTIL LP-J > LP-ELIG-COUNT OR LP-ROUTE-FOUND = 1
                    IF LP-EL-LEN(LP-J) = LP-LEAD-ROUTELEN AND
                       LP-EL-TEXT(LP-J)(1:LP-EL-LEN(LP-J)) =
                       LP-LEAD-ROUTE(1:LP-LEAD-ROUTELEN)
                       MOVE 1 TO LP-ROUTE-FOUND
                    END-IF
                 END-PERFORM
                 IF LP-ROUTE-FOUND = 1
                    MOVE LP-LEAD-ROUTELEN TO LP-CHOSEN-ROUTELEN
                    MOVE LP-LEAD-ROUTE(1:LP-LEAD-ROUTELEN)
                      TO LP-CHOSEN-ROUTE(1:LP-LEAD-ROUTELEN)
                 END-IF
              END-IF
              IF LP-CHOSEN-ROUTELEN = 0
                 MOVE 1 TO LP-FAIL
                 MOVE SPACES TO LP-ERRBUF
                 STRING 'subagent "'
                   LP-A-NAME(LP-I)(1:LP-A-NAMELEN(LP-I))
                   '" omitted "model" for specialist role "'
                   LP-REQ-ROLE(1:LP-REQ-ROLELEN)
                   '" and neither its preferred model nor the lead''s '
                   'route is eligible; specify one of: '
                   DELIMITED BY SIZE INTO LP-ERRBUF
                 END-STRING
                 PERFORM LP-APPEND-ELIGIBLE-ROUTES
                 EXIT PARAGRAPH
              END-IF
           END-IF
           MOVE LP-REQ-ROLELEN TO LP-JOB-ROLELEN
           MOVE LP-REQ-ROLE(1:LP-REQ-ROLELEN)
             TO LP-JOB-ROLE(1:LP-REQ-ROLELEN)
           IF LP-SP-LIM-REQ < LP-JOB-REQ
              MOVE LP-SP-LIM-REQ TO LP-JOB-REQ
           END-IF
           IF LP-JOB-REQ < 2
              MOVE 1 TO LP-FAIL
              MOVE LP-JOB-REQ TO LP-FMT-VAL
              PERFORM LP-BUILD-LOW-REQUEST-ERROR
              EXIT PARAGRAPH
           END-IF
           MOVE LP-LIM-TOOL TO LP-JOB-TOOL
           IF LP-SP-LIM-TOOL < LP-JOB-TOOL
              MOVE LP-SP-LIM-TOOL TO LP-JOB-TOOL
           END-IF
           MOVE 1 TO LP-JOB-TOOL-PRESENT
           IF LP-SP-LIM-WALL < LP-JOB-SECONDS
              MOVE LP-SP-LIM-WALL TO LP-JOB-SECONDS
           END-IF
           IF LP-JOB-SECONDS < 20
              MOVE 1 TO LP-FAIL
              MOVE SPACES TO LP-ERRBUF
              STRING "insufficient time remaining in this turn to "
                "start subagents; continue without them"
                DELIMITED BY SIZE INTO LP-ERRBUF
              END-STRING
              EXIT PARAGRAPH
           END-IF
           IF LP-SP-LIM-CONC < LP-JOB-CONC
              MOVE LP-SP-LIM-CONC TO LP-JOB-CONC
           END-IF
           MOVE 1 TO LP-JOB-ROUTE-PRESENT
           MOVE LP-CHOSEN-ROUTELEN TO LP-JOB-ROUTELEN
           MOVE LP-CHOSEN-ROUTE(1:LP-CHOSEN-ROUTELEN)
             TO LP-JOB-ROUTE(1:LP-CHOSEN-ROUTELEN).

       LP-ADD-ELIGIBLE-DEFAULT.
           IF LP-DEFAULT-ROUTELEN < 1 OR LP-DEFAULT-ROUTELEN > 256
              EXIT PARAGRAPH
           END-IF
           MOVE LP-DEFAULT-ROUTELEN TO LP-TEMP-ROUTELEN
           MOVE LP-DEFAULT-ROUTE(1:LP-DEFAULT-ROUTELEN)
             TO LP-TEMP-ROUTE(1:LP-DEFAULT-ROUTELEN)
           PERFORM LP-PARENT-ROUTE-MATCH
           IF LP-OK = 0
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO LP-OK
           PERFORM VARYING LP-AED-J FROM 1 BY 1
              UNTIL LP-AED-J > LP-SP-ROUTE-COUNT OR LP-OK = 1
              IF LP-SR-LEN(LP-AED-J) = LP-DEFAULT-ROUTELEN AND
                 LP-SR-TEXT(LP-AED-J)(1:LP-SR-LEN(LP-AED-J)) =
                 LP-DEFAULT-ROUTE(1:LP-DEFAULT-ROUTELEN)
                 MOVE 1 TO LP-OK
              END-IF
           END-PERFORM
           IF LP-OK = 0
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO LP-OK
           PERFORM VARYING LP-AED-J FROM 1 BY 1
              UNTIL LP-AED-J > LP-ELIG-COUNT OR LP-OK = 1
              IF LP-EL-LEN(LP-AED-J) = LP-DEFAULT-ROUTELEN AND
                 LP-EL-TEXT(LP-AED-J)(1:LP-EL-LEN(LP-AED-J)) =
                 LP-DEFAULT-ROUTE(1:LP-DEFAULT-ROUTELEN)
                 MOVE 1 TO LP-OK
              END-IF
           END-PERFORM
           IF LP-OK = 1 OR LP-ELIG-COUNT >= 64
              EXIT PARAGRAPH
           END-IF
           ADD 1 TO LP-ELIG-COUNT
           MOVE LP-DEFAULT-ROUTELEN
             TO LP-EL-LEN(LP-ELIG-COUNT)
           MOVE LP-DEFAULT-ROUTE(1:LP-DEFAULT-ROUTELEN)
             TO LP-EL-TEXT(LP-ELIG-COUNT)(1:LP-DEFAULT-ROUTELEN).

       LP-ADD-ELIGIBLE-ROUTE.
           IF LP-TEMP-ROUTELEN < 1 OR LP-TEMP-ROUTELEN > 256
              EXIT PARAGRAPH
           END-IF
           PERFORM LP-PARENT-ROUTE-MATCH
           IF LP-OK = 0
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO LP-OK
           PERFORM VARYING LP-AER-J FROM 1 BY 1
              UNTIL LP-AER-J > LP-ELIG-COUNT OR LP-OK = 1
              IF LP-EL-LEN(LP-AER-J) = LP-TEMP-ROUTELEN AND
                 LP-EL-TEXT(LP-AER-J)(1:LP-EL-LEN(LP-AER-J)) =
                 LP-TEMP-ROUTE(1:LP-TEMP-ROUTELEN)
                 MOVE 1 TO LP-OK
              END-IF
           END-PERFORM
           IF LP-OK = 0 AND LP-ELIG-COUNT < 64
              ADD 1 TO LP-ELIG-COUNT
              MOVE LP-TEMP-ROUTELEN TO LP-EL-LEN(LP-ELIG-COUNT)
              MOVE LP-TEMP-ROUTE(1:LP-TEMP-ROUTELEN)
                TO LP-EL-TEXT(LP-ELIG-COUNT)(1:LP-TEMP-ROUTELEN)
           END-IF.

       LP-PARENT-ROUTE-MATCH.
           MOVE 0 TO LP-OK
           IF LP-TEMP-ROUTELEN < 1 OR LP-TEMP-ROUTELEN > 256
              EXIT PARAGRAPH
           END-IF
           IF LP-JOB-ROUTE-EXPLICIT = 1
              PERFORM VARYING LP-PRM-J FROM 1 BY 1
                 UNTIL LP-PRM-J > LP-PR-COUNT OR LP-OK = 1
                 IF LP-PR-LEN(LP-PRM-J) = LP-TEMP-ROUTELEN AND
                    LP-PR-TEXT(LP-PRM-J)(1:LP-PR-LEN(LP-PRM-J)) =
                    LP-TEMP-ROUTE(1:LP-TEMP-ROUTELEN)
                    MOVE 1 TO LP-OK
                 END-IF
              END-PERFORM
           ELSE
              PERFORM VARYING LP-PRM-J FROM 1 BY 1
                 UNTIL LP-PRM-J > LP-OFFER-COUNT OR LP-OK = 1
                 IF LP-OF-ROUTELEN(LP-PRM-J) = LP-TEMP-ROUTELEN AND
                    LP-OF-ROUTE(LP-PRM-J)
                      (1:LP-OF-ROUTELEN(LP-PRM-J)) =
                    LP-TEMP-ROUTE(1:LP-TEMP-ROUTELEN)
                    MOVE 1 TO LP-OK
                 END-IF
              END-PERFORM
           END-IF
           EXIT.

       LP-LOAD-PARENT-ROUTES.
           MOVE 0 TO LP-PR-COUNT
           IF LP-JOB-ROUTE-EXPLICIT NOT = 1
              EXIT PARAGRAPH
           END-IF
           IF LP-CONFIG-DIRLEN = 0
              MOVE 1 TO LP-FAIL
              MOVE "configuration directory is unavailable" TO LP-ERRBUF
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO LP-ROLE-ERR LP-ROLE-JSON
           MOVE 0 TO LP-ROLE-JSONLEN
           CALL "ROLE-OPEN" USING LP-CONFIG-DIR LP-CONFIG-DIRLEN
             LP-LEAD-ROLE LP-LEAD-ROLELEN LP-FOLDER LP-FOLDERLEN
             LP-ROLE-JSON 1048576 LP-ROLE-JSONLEN LP-ROLE-ERR
           IF LP-ROLE-ERR NOT = SPACES
              MOVE 1 TO LP-FAIL
              MOVE LP-ROLE-ERR TO LP-ERRBUF
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO LP-JERR
           CALL "JSON-PARSE" USING LP-ROLE-JSON LP-ROLE-JSONLEN
             LP-ROOT LP-JERR LP-JERRPOS
           IF LP-ROOT = 0
              MOVE 1 TO LP-FAIL
              MOVE "invalid canonical role JSON" TO LP-ERRBUF
              EXIT PARAGRAPH
           END-IF
           MOVE "routes" TO LP-KEY
           MOVE 6 TO LP-KEYLEN
           PERFORM LP-FIND-SET
           IF LP-CHILD <= 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-ARRAY-COUNT" USING LP-CHILD LP-CNT
           IF LP-CNT > 64
              MOVE 1 TO LP-FAIL
              MOVE "resource_limit: lead role has too many routes"
                TO LP-ERRBUF
              EXIT PARAGRAPH
           END-IF
           MOVE LP-CHILD TO LP-CHILD2
           PERFORM VARYING LP-J FROM 1 BY 1 UNTIL LP-J > LP-CNT
              CALL "JSON-ARRAY-AT" USING LP-CHILD2 LP-J LP-ITEM
              CALL "JSON-GET-STRING" USING LP-ITEM LP-STR
                1048576 LP-STRLEN LP-JERR
              IF LP-JERR NOT = SPACES OR LP-STRLEN > 256
                 MOVE 1 TO LP-FAIL
                 MOVE "invalid canonical role route" TO LP-ERRBUF
                 EXIT PARAGRAPH
              END-IF
              ADD 1 TO LP-PR-COUNT
              MOVE LP-STRLEN TO LP-PR-LEN(LP-PR-COUNT)
              IF LP-STRLEN > 0
                 MOVE LP-STR(1:LP-STRLEN)
                   TO LP-PR-TEXT(LP-PR-COUNT)(1:LP-STRLEN)
              END-IF
           END-PERFORM.

       LP-PARENT-ROUTE-ALLOWED.
           MOVE 0 TO LP-PARENT-ROUTE-PRESENT
           IF LP-BY-USER-IN = 1
              MOVE 1 TO LP-PARENT-ROUTE-PRESENT
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING LP-J FROM 1 BY 1
              UNTIL LP-J > LP-OFFER-COUNT OR
              LP-PARENT-ROUTE-PRESENT = 1
              IF LP-OF-ROUTELEN(LP-J) = LP-TEMP-ROUTELEN AND
                 LP-OF-ROUTE(LP-J)(1:LP-OF-ROUTELEN(LP-J)) =
                 LP-TEMP-ROUTE(1:LP-TEMP-ROUTELEN)
                 MOVE 1 TO LP-PARENT-ROUTE-PRESENT
              END-IF
           END-PERFORM.

       LP-APPEND-OFFER-ROUTES.
           MOVE SPACES TO LP-LIT
           MOVE 1 TO LP-PTR
           PERFORM VARYING LP-J FROM 1 BY 1 UNTIL LP-J > LP-OFFER-COUNT
              IF LP-J = 1
                 STRING " " DELIMITED BY SIZE
                   INTO LP-LIT WITH POINTER LP-PTR
                 END-STRING
              ELSE
                 STRING ", " DELIMITED BY SIZE
                   INTO LP-LIT WITH POINTER LP-PTR
                 END-STRING
              END-IF
              IF LP-OF-ROUTELEN(LP-J) > 0
                 STRING LP-OF-ROUTE(LP-J)(1:LP-OF-ROUTELEN(LP-J))
                   DELIMITED BY SIZE INTO LP-LIT WITH POINTER LP-PTR
                 END-STRING
              END-IF
           END-PERFORM
           PERFORM LP-APPEND-ERR-LIT.

       LP-APPEND-ELIGIBLE-ROUTES.
           MOVE SPACES TO LP-LIT
           MOVE 1 TO LP-PTR
           PERFORM VARYING LP-J FROM 1 BY 1
              UNTIL LP-J > LP-ELIG-COUNT
              IF LP-J = 1
                 STRING " " DELIMITED BY SIZE
                   INTO LP-LIT WITH POINTER LP-PTR
                 END-STRING
              ELSE
                 STRING ", " DELIMITED BY SIZE
                   INTO LP-LIT WITH POINTER LP-PTR
                 END-STRING
              END-IF
              IF LP-EL-LEN(LP-J) > 0
                 STRING LP-EL-TEXT(LP-J)(1:LP-EL-LEN(LP-J))
                   DELIMITED BY SIZE INTO LP-LIT WITH POINTER LP-PTR
                 END-STRING
              END-IF
           END-PERFORM
           PERFORM LP-APPEND-ERR-LIT.

       LP-OPEN-SPEC-ROLE.
           MOVE SPACES TO LP-ROLE-ERR LP-ROLE-JSON
           MOVE 0 TO LP-ROLE-JSONLEN
           CALL "ROLE-OPEN" USING LP-CONFIG-DIR LP-CONFIG-DIRLEN
             LP-SPEC-NAME LP-SPEC-NAMELEN LP-FOLDER LP-FOLDERLEN
             LP-ROLE-JSON 1048576 LP-ROLE-JSONLEN LP-ROLE-ERR
           IF LP-ROLE-ERR NOT = SPACES
              MOVE 1 TO LP-FAIL
              MOVE LP-ROLE-ERR TO LP-ERRBUF
              EXIT PARAGRAPH
           END-IF
           PERFORM LP-EXTRACT-SPEC-ROLE.

       LP-EXTRACT-SPEC-ROLE.
           MOVE 0 TO LP-SP-FROMLEN LP-SP-ROUTE-COUNT
           MOVE 0 TO LP-SP-PREF-PRESENT LP-SP-PREFLEN
           MOVE 0 TO LP-SP-VIEW-PRESENT LP-SP-WRITE-COUNT
           MOVE 20 TO LP-SP-LIM-REQ
           MOVE 40 TO LP-SP-LIM-TOOL
           MOVE 600 TO LP-SP-LIM-WALL
           MOVE 100 TO LP-SP-LIM-SUBREQ
           MOVE 40 TO LP-SP-LIM-SEARCH
           MOVE 8 TO LP-SP-LIM-CONC
           MOVE SPACES TO LP-SP-FROM LP-SP-PREF
           MOVE SPACES TO LP-JERR
           CALL "JSON-PARSE" USING LP-ROLE-JSON LP-ROLE-JSONLEN
             LP-ROOT LP-JERR LP-JERRPOS
           IF LP-ROOT = 0
              MOVE 1 TO LP-FAIL
              MOVE "invalid canonical role JSON" TO LP-ERRBUF
              EXIT PARAGRAPH
           END-IF
           MOVE "from" TO LP-KEY
           MOVE 4 TO LP-KEYLEN
           PERFORM LP-FIND-SET
           IF LP-CHILD > 0
              CALL "JSON-GET-STRING" USING LP-CHILD LP-SP-FROM
                16 LP-SP-FROMLEN LP-JERR
           END-IF
           MOVE "routes" TO LP-KEY
           MOVE 6 TO LP-KEYLEN
           PERFORM LP-FIND-SET
           IF LP-CHILD > 0
              CALL "JSON-ARRAY-COUNT" USING LP-CHILD LP-CNT
              IF LP-CNT > 64
                 MOVE 64 TO LP-CNT
              END-IF
              MOVE LP-CHILD TO LP-CHILD2
              PERFORM VARYING LP-J FROM 1 BY 1 UNTIL LP-J > LP-CNT
                 CALL "JSON-ARRAY-AT" USING LP-CHILD2 LP-J LP-ITEM
                 CALL "JSON-GET-STRING" USING LP-ITEM LP-STR
                   1048576 LP-STRLEN LP-JERR
                 IF LP-JERR = SPACES AND LP-STRLEN <= 256
                    ADD 1 TO LP-SP-ROUTE-COUNT
                    MOVE LP-STRLEN
                      TO LP-SR-LEN(LP-SP-ROUTE-COUNT)
                    IF LP-STRLEN > 0
                       MOVE LP-STR(1:LP-STRLEN)
                         TO LP-SR-TEXT(LP-SP-ROUTE-COUNT)
                           (1:LP-STRLEN)
                    END-IF
                 END-IF
              END-PERFORM
           END-IF
           MOVE "preferred_model" TO LP-KEY
           MOVE 15 TO LP-KEYLEN
           PERFORM LP-FIND-SET
           IF LP-CHILD > 0
              CALL "JSON-TYPE" USING LP-CHILD LP-TYPE
              IF LP-TYPE = 3
                 CALL "JSON-GET-STRING" USING LP-CHILD LP-SP-PREF
                   256 LP-SP-PREFLEN LP-JERR
                 IF LP-JERR = SPACES
                    MOVE 1 TO LP-SP-PREF-PRESENT
                 END-IF
              END-IF
           END-IF
           MOVE "view" TO LP-KEY
           MOVE 4 TO LP-KEYLEN
           PERFORM LP-FIND-SET
           IF LP-CHILD > 0
              CALL "JSON-TYPE" USING LP-CHILD LP-TYPE
              IF LP-TYPE = 1
                 MOVE 1 TO LP-SP-VIEW-PRESENT
                 MOVE LP-CHILD TO LP-CHILD2
                 MOVE "write" TO LP-KEY
                 MOVE 5 TO LP-KEYLEN
                 CALL "JSON-FIND" USING LP-CHILD2 LP-KEY LP-KEYLEN
                   LP-ITEM
                 IF LP-ITEM > 0
                    CALL "JSON-ARRAY-COUNT" USING LP-ITEM
                      LP-SP-WRITE-COUNT
                 END-IF
              END-IF
           END-IF
           MOVE "limits" TO LP-KEY
           MOVE 6 TO LP-KEYLEN
           PERFORM LP-FIND-SET
           IF LP-CHILD > 0
              CALL "JSON-TYPE" USING LP-CHILD LP-TYPE
              IF LP-TYPE = 1
                 MOVE LP-CHILD TO LP-CHILD2
                 MOVE "max_requests" TO LP-KEY
                 MOVE 12 TO LP-KEYLEN
                 CALL "JSON-FIND" USING LP-CHILD2 LP-KEY LP-KEYLEN
                   LP-ITEM
                 IF LP-ITEM > 0
                    CALL "JSON-GET-INT" USING LP-ITEM LP-VAL LP-OK
                    IF LP-OK = 1
                       MOVE LP-VAL TO LP-SP-LIM-REQ
                    END-IF
                 END-IF
                 MOVE "max_tool_calls" TO LP-KEY
                 MOVE 14 TO LP-KEYLEN
                 CALL "JSON-FIND" USING LP-CHILD2 LP-KEY LP-KEYLEN
                   LP-ITEM
                 IF LP-ITEM > 0
                    CALL "JSON-GET-INT" USING LP-ITEM LP-VAL LP-OK
                    IF LP-OK = 1
                       MOVE LP-VAL TO LP-SP-LIM-TOOL
                    END-IF
                 END-IF
                 MOVE "max_wall_seconds" TO LP-KEY
                 MOVE 16 TO LP-KEYLEN
                 CALL "JSON-FIND" USING LP-CHILD2 LP-KEY LP-KEYLEN
                   LP-ITEM
                 IF LP-ITEM > 0
                    CALL "JSON-GET-INT" USING LP-ITEM LP-VAL LP-OK
                    IF LP-OK = 1
                       MOVE LP-VAL TO LP-SP-LIM-WALL
                    END-IF
                 END-IF
                 MOVE "max_subagent_concurrency" TO LP-KEY
                 MOVE 24 TO LP-KEYLEN
                 CALL "JSON-FIND" USING LP-CHILD2 LP-KEY LP-KEYLEN
                   LP-ITEM
                 IF LP-ITEM > 0
                    CALL "JSON-GET-INT" USING LP-ITEM LP-VAL LP-OK
                    IF LP-OK = 1
                       MOVE LP-VAL TO LP-SP-LIM-CONC
                    END-IF
                 END-IF
              END-IF
           END-IF.

       LP-PROJECT-OPTIN.
           MOVE 0 TO LP-OPTIN-OK
           IF LP-ALLOW-COUNT = 0
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO LP-OPTIN-ROOT
           MOVE 0 TO LP-OPTIN-ROOTLEN
           CALL "ROLE-PROJECT-ROOT" USING LP-FOLDER LP-FOLDERLEN
             LP-OPTIN-ROOT 4096 LP-OPTIN-ROOTLEN LP-ERRBUF
           IF LP-ERRBUF NOT = SPACES OR LP-OPTIN-ROOTLEN = 0
              MOVE SPACES TO LP-ERRBUF
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING LP-J FROM 1 BY 1
              UNTIL LP-J > LP-ALLOW-COUNT OR LP-OPTIN-OK = 1
              MOVE SPACES TO LP-STR
              IF LP-AL-LEN(LP-J) > 0
                 MOVE LP-AL-TEXT(LP-J)(1:LP-AL-LEN(LP-J))
                   TO LP-STR(1:LP-AL-LEN(LP-J))
              END-IF
              MOVE LP-AL-LEN(LP-J) TO LP-STRLEN
              MOVE 0 TO LP-OPTIN-COLON
              PERFORM VARYING LP-K FROM LP-STRLEN BY -1
                 UNTIL LP-K < 1 OR LP-OPTIN-COLON > 0
                 IF LP-STR(LP-K:1) = ":"
                    MOVE LP-K TO LP-OPTIN-COLON
                 END-IF
              END-PERFORM
              IF LP-OPTIN-COLON > 1 AND LP-OPTIN-COLON < LP-STRLEN
                 COMPUTE LP-OPTIN-DIRLEN = LP-OPTIN-COLON - 1
                 COMPUTE LP-OPTIN-NAMELEN = LP-STRLEN - LP-OPTIN-COLON
                 MOVE SPACES TO LP-OPTIN-NAME
                 MOVE LP-STR(LP-OPTIN-COLON + 1:LP-OPTIN-NAMELEN)
                   TO LP-OPTIN-NAME(1:LP-OPTIN-NAMELEN)
                 IF LP-OPTIN-NAMELEN = LP-SPEC-NAMELEN
                    IF LP-OPTIN-NAME(1:LP-OPTIN-NAMELEN) =
                       LP-SPEC-NAME(1:LP-SPEC-NAMELEN)
                       MOVE LP-STR(1:LP-OPTIN-DIRLEN)
                         TO LP-OPTIN-DIR(1:LP-OPTIN-DIRLEN)
                       MOVE LP-OPTIN-DIRLEN TO LP-OPTIN-DIRLEN
                       CALL "sp_realpath" USING LP-OPTIN-DIR
                         LP-OPTIN-DIRLEN LP-OPTIN-REAL 4096
                         LP-OPTIN-REALLEN RETURNING LP-RC
                       IF LP-RC = 0 AND
                          LP-OPTIN-REALLEN = LP-OPTIN-ROOTLEN
                          IF LP-OPTIN-REAL(1:LP-OPTIN-REALLEN) =
                             LP-OPTIN-ROOT(1:LP-OPTIN-ROOTLEN)
                             MOVE 1 TO LP-OPTIN-OK
                          END-IF
                       END-IF
                    END-IF
                 END-IF
              END-IF
           END-PERFORM.

       LP-BUILD-GIVEN.
           MOVE 0 TO LP-GIVENLEN LP-GIVEN-PRESENT
           MOVE SPACES TO LP-GIVEN
           IF LP-A-GIVE-COUNT(LP-I) = 0
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING LP-GIVE-IDX FROM 1 BY 1
              UNTIL LP-GIVE-IDX > LP-A-GIVE-COUNT(LP-I) OR
              LP-FAIL = 1
              COMPUTE LP-N = (LP-I - 1) * 16 + LP-GIVE-IDX
              MOVE LP-GV-LEN(LP-N) TO LP-GIVE-NAMELEN
              MOVE SPACES TO LP-GIVE-NAME
              IF LP-GIVE-NAMELEN > 0
                 MOVE LP-GV-TEXT(LP-N)(1:LP-GIVE-NAMELEN)
                   TO LP-GIVE-NAME(1:LP-GIVE-NAMELEN)
              END-IF
              IF LP-GIVE-NAMELEN = 4 AND
                 LP-GIVE-NAME(1:4) = "user"
                 PERFORM LP-GIVEN-USER
              ELSE
                 PERFORM LP-GIVEN-SUBAGENT
              END-IF
              IF LP-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
              IF LP-GIVENLEN > 0
                 MOVE SPACES TO LP-LIT
                 MOVE X"0A0A" TO LP-LIT(1:2)
                 MOVE 2 TO LP-LITLEN
                 PERFORM LP-GIVEN-APPEND-LIT
              END-IF
              PERFORM LP-GIVEN-APPEND-PART
           END-PERFORM
           IF LP-FAIL = 0 AND LP-GIVENLEN > 0
              MOVE 1 TO LP-GIVEN-PRESENT
           END-IF.

       LP-GIVEN-USER.
           IF LP-USER-PRESENT NOT = 1
              MOVE 1 TO LP-FAIL
              MOVE "no user message is available to quote" TO LP-ERRBUF
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO LP-ENC-IN
           IF LP-USER-TEXTLEN > 0
              MOVE LP-USER-TEXT(1:LP-USER-TEXTLEN)
                TO LP-ENC-IN(1:LP-USER-TEXTLEN)
           END-IF
           MOVE LP-USER-TEXTLEN TO LP-ENC-INLEN
           MOVE "user" TO LP-ENC-TAG
           MOVE 4 TO LP-ENC-TAGLEN
           MOVE SPACES TO LP-ENC-ATTR
           MOVE 0 TO LP-ENC-ATTRLEN
           PERFORM LP-ENCLOSE-BLOCK
           IF LP-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE LP-ENC-OUT(1:LP-ENC-OUTLEN) TO LP-GPART(1:LP-ENC-OUTLEN)
           MOVE LP-ENC-OUTLEN TO LP-GPARTLEN
           IF LP-USER-PIPED-PRESENT = 1
              MOVE LP-USER-PIPED(1:LP-USER-PIPEDLEN)
                TO LP-ENC-IN(1:LP-USER-PIPEDLEN)
              MOVE LP-USER-PIPEDLEN TO LP-ENC-INLEN
              MOVE "stdin" TO LP-ENC-TAG
              MOVE 5 TO LP-ENC-TAGLEN
              MOVE SPACES TO LP-ENC-ATTR
              MOVE 0 TO LP-ENC-ATTRLEN
              PERFORM LP-ENCLOSE-BLOCK
              IF LP-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
              IF LP-GPARTLEN + 2 + LP-ENC-OUTLEN > 1048576
                 MOVE 1 TO LP-FAIL
                 MOVE "resource_limit: quoted material too large"
                   TO LP-ERRBUF
                 EXIT PARAGRAPH
              END-IF
              MOVE X"0A0A" TO LP-GPART(LP-GPARTLEN + 1:2)
              ADD 2 TO LP-GPARTLEN
              MOVE LP-ENC-OUT(1:LP-ENC-OUTLEN)
                TO LP-GPART(LP-GPARTLEN + 1:LP-ENC-OUTLEN)
              ADD LP-ENC-OUTLEN TO LP-GPARTLEN
           END-IF.

       LP-GIVEN-SUBAGENT.
           MOVE "name" TO LP-LIT
           MOVE 4 TO LP-LITLEN
           CALL "ROLE-CHECK-NAME" USING LP-LIT LP-LITLEN
             LP-GIVE-NAME LP-GIVE-NAMELEN LP-ERRBUF
           IF LP-ERRBUF NOT = SPACES
              MOVE 1 TO LP-FAIL
              EXIT PARAGRAPH
           END-IF
           IF LP-LEAD-DIRLEN + 9 + LP-GIVE-NAMELEN > 4096
              MOVE 1 TO LP-FAIL
              MOVE "resource_limit: subagent path too long"
                TO LP-ERRBUF
              EXIT PARAGRAPH
           END-IF
           MOVE LP-LEAD-DIR(1:LP-LEAD-DIRLEN)
             TO LP-PATH(1:LP-LEAD-DIRLEN)
           MOVE "/helpers/" TO LP-PATH(LP-LEAD-DIRLEN + 1:9)
           COMPUTE LP-N = LP-LEAD-DIRLEN + 9
           MOVE LP-GIVE-NAME(1:LP-GIVE-NAMELEN)
             TO LP-PATH(LP-N + 1:LP-GIVE-NAMELEN)
           COMPUTE LP-PATHLEN = LP-N + LP-GIVE-NAMELEN
           MOVE LP-PATH(1:LP-PATHLEN) TO LP-PATH2(1:LP-PATHLEN)
           STRING "/journal.hlog" DELIMITED BY SIZE
             INTO LP-PATH2(LP-PATHLEN + 1:13)
           END-STRING
           COMPUTE LP-PATH2LEN = LP-PATHLEN + 13
           CALL "sp_file_exists" USING LP-PATH2 LP-PATH2LEN
             LP-EXISTS RETURNING LP-RC
           IF LP-RC NOT = 0 OR LP-EXISTS NOT = 1
              MOVE 1 TO LP-FAIL
              MOVE SPACES TO LP-ERRBUF
              STRING 'subagent "'
                LP-GIVE-NAME(1:LP-GIVE-NAMELEN)
                '" does not exist yet'
                DELIMITED BY SIZE INTO LP-ERRBUF
              END-STRING
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO LP-REC-ERR
           CALL "JOURNAL-READ" USING LP-PATH LP-PATHLEN
             LP-REC-ERR LP-REC-TAILCODE LP-REC-TAILOFF LP-REC-TAILDET
           IF LP-REC-ERR NOT = SPACES
              MOVE 1 TO LP-FAIL
              MOVE LP-REC-ERR TO LP-ERRBUF
              EXIT PARAGRAPH
           END-IF
           CALL "JOURNAL-ENDING" USING LP-PATH LP-PATHLEN
             LP-ENDING-STATE LP-ENDING-WHY LP-ENDING-WHYLEN
             LP-ENDING-BYUSER LP-REC-ERR
           IF LP-REC-ERR NOT = SPACES
              MOVE 1 TO LP-FAIL
              MOVE LP-REC-ERR TO LP-ERRBUF
              EXIT PARAGRAPH
           END-IF
           IF LP-ENDING-STATE NOT = "finished"
              MOVE 1 TO LP-FAIL
              MOVE SPACES TO LP-ERRBUF
              STRING 'subagent "'
                LP-GIVE-NAME(1:LP-GIVE-NAMELEN)
                '" did not produce a completed answer'
                DELIMITED BY SIZE INTO LP-ERRBUF
              END-STRING
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO LP-ANSWER-PRESENT LP-ANSWERLEN
           MOVE SPACES TO LP-ANSWER
           CALL "JOURNAL-RECORD-COUNT" USING LP-REC-COUNT
           PERFORM VARYING LP-J FROM 1 BY 1 UNTIL LP-J > LP-REC-COUNT
              CALL "JOURNAL-RECORD-KIND" USING LP-J LP-REC-KIND
              IF LP-REC-KIND = 5
                 MOVE LP-J TO LP-CUR-REC
                 PERFORM LP-LOAD-RECORD
                 IF LP-FAIL = 1
                    EXIT PARAGRAPH
                 END-IF
                 MOVE "outcome" TO LP-JKEY
                 MOVE 7 TO LP-JKEYLEN
                 PERFORM LP-FIND-PAYLOAD
                 IF LP-JCHILD > 0
                    CALL "JSON-TYPE" USING LP-JCHILD LP-JTYPE
                    IF LP-JTYPE = 1
                       MOVE LP-JCHILD TO LP-JCHILD2
                       MOVE LP-JCHILD2 TO LP-OUTCOME-NODE
                       MOVE "outcome" TO LP-JKEY
                       MOVE 7 TO LP-JKEYLEN
                       CALL "JSON-FIND" USING LP-JCHILD2 LP-JKEY
                         LP-JKEYLEN LP-JCHILD
                       IF LP-JCHILD > 0
                          CALL "JSON-GET-STRING" USING LP-JCHILD
                            LP-STR 1048576 LP-STRLEN LP-JERR
                          IF LP-JERR = SPACES AND LP-STRLEN = 5
                             IF LP-STR(1:5) = "model"
                                PERFORM LP-CAPTURE-ANSWER
                             END-IF
                          END-IF
                       END-IF
                    END-IF
                 END-IF
              END-IF
           END-PERFORM
           IF LP-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF LP-ANSWER-PRESENT NOT = 1
              MOVE 1 TO LP-FAIL
              MOVE SPACES TO LP-ERRBUF
              STRING 'subagent "'
                LP-GIVE-NAME(1:LP-GIVE-NAMELEN)
                '" did not produce a completed answer'
                DELIMITED BY SIZE INTO LP-ERRBUF
              END-STRING
              EXIT PARAGRAPH
           END-IF
           MOVE LP-ANSWER(1:LP-ANSWERLEN) TO LP-ENC-IN(1:LP-ANSWERLEN)
           MOVE LP-ANSWERLEN TO LP-ENC-INLEN
           MOVE "subagent" TO LP-ENC-TAG
           MOVE 8 TO LP-ENC-TAGLEN
           MOVE SPACES TO LP-ENC-ATTR
           STRING ' name="' LP-GIVE-NAME(1:LP-GIVE-NAMELEN) '"'
             DELIMITED BY SIZE INTO LP-ENC-ATTR
           END-STRING
           MOVE 0 TO LP-ENC-ATTRLEN
           PERFORM VARYING LP-J FROM 512 BY -1 UNTIL LP-J < 1
              IF LP-ENC-ATTR(LP-J:1) NOT = SPACE
                 MOVE LP-J TO LP-ENC-ATTRLEN
                 EXIT PERFORM
              END-IF
           END-PERFORM
           PERFORM LP-ENCLOSE-BLOCK
           IF LP-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE LP-ENC-OUT(1:LP-ENC-OUTLEN) TO LP-GPART(1:LP-ENC-OUTLEN)
           MOVE LP-ENC-OUTLEN TO LP-GPARTLEN.

       LP-CAPTURE-ANSWER.
           MOVE "status" TO LP-JKEY
           MOVE 6 TO LP-JKEYLEN
           CALL "JSON-FIND" USING LP-OUTCOME-NODE LP-JKEY LP-JKEYLEN
             LP-JCHILD
           IF LP-JCHILD <= 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-GET-STRING" USING LP-JCHILD LP-STR
             1048576 LP-STRLEN LP-JERR
           IF LP-JERR NOT = SPACES OR LP-STRLEN NOT = 9
              EXIT PARAGRAPH
           END-IF
           IF LP-STR(1:9) NOT = "completed"
              EXIT PARAGRAPH
           END-IF
           MOVE "tool_calls" TO LP-JKEY
           MOVE 10 TO LP-JKEYLEN
           CALL "JSON-FIND" USING LP-OUTCOME-NODE LP-JKEY LP-JKEYLEN
             LP-JCHILD
           IF LP-JCHILD > 0
              CALL "JSON-ARRAY-COUNT" USING LP-JCHILD LP-JCNT
              IF LP-JCNT > 0
                 EXIT PARAGRAPH
              END-IF
           END-IF
           MOVE "text" TO LP-JKEY
           MOVE 4 TO LP-JKEYLEN
           CALL "JSON-FIND" USING LP-OUTCOME-NODE LP-JKEY LP-JKEYLEN
             LP-JCHILD
           IF LP-JCHILD <= 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-GET-STRING" USING LP-JCHILD LP-ANSWER
             1048576 LP-ANSWERLEN LP-JERR
           IF LP-JERR = SPACES
              MOVE 1 TO LP-ANSWER-PRESENT
           END-IF.

       LP-GIVEN-APPEND-LIT.
           IF LP-GIVENLEN + LP-LITLEN > 1048576
              MOVE 1 TO LP-FAIL
              MOVE "resource_limit: quoted material too large"
                TO LP-ERRBUF
              EXIT PARAGRAPH
           END-IF
           MOVE LP-LIT(1:LP-LITLEN)
             TO LP-GIVEN(LP-GIVENLEN + 1:LP-LITLEN)
           ADD LP-LITLEN TO LP-GIVENLEN.

       LP-GIVEN-APPEND-PART.
           IF LP-GIVENLEN + LP-GPARTLEN > 1048576
              MOVE 1 TO LP-FAIL
              MOVE "resource_limit: quoted material too large"
                TO LP-ERRBUF
              EXIT PARAGRAPH
           END-IF
           MOVE LP-GPART(1:LP-GPARTLEN)
             TO LP-GIVEN(LP-GIVENLEN + 1:LP-GPARTLEN)
           ADD LP-GPARTLEN TO LP-GIVENLEN.

       LP-ENCLOSE-BLOCK.
           MOVE 0 TO LP-ENC-ERR LP-ENC-OUTLEN
           MOVE SPACES TO LP-ENC-OUT LP-ENC-TMP
           IF LP-ENC-INLEN > 1048576
              MOVE 1 TO LP-FAIL
              MOVE "resource_limit: quoted material too large"
                TO LP-ERRBUF
              EXIT PARAGRAPH
           END-IF
           MOVE LP-ENC-IN(1:LP-ENC-INLEN)
             TO LP-ENC-TMP(1:LP-ENC-INLEN)
           MOVE LP-ENC-INLEN TO LP-ENC-TMPLEN
      * Sequential replacement of tag escape prefixes.
           MOVE 1 TO LP-ENC-PHASE
           PERFORM UNTIL LP-ENC-PHASE > 5 OR LP-ENC-ERR = 1
              EVALUATE LP-ENC-PHASE
                 WHEN 1
                    MOVE "</" TO LP-ENC-PREFIX
                    MOVE 2 TO LP-ENC-PREFIXLEN
                 WHEN 2
                    MOVE "<user" TO LP-ENC-PREFIX
                    MOVE 5 TO LP-ENC-PREFIXLEN
                 WHEN 3
                    MOVE "<stdin" TO LP-ENC-PREFIX
                    MOVE 6 TO LP-ENC-PREFIXLEN
                 WHEN 4
                    MOVE "<subagent" TO LP-ENC-PREFIX
                    MOVE 9 TO LP-ENC-PREFIXLEN
                 WHEN OTHER
                    MOVE "<helper" TO LP-ENC-PREFIX
                    MOVE 7 TO LP-ENC-PREFIXLEN
              END-EVALUATE
              MOVE SPACES TO LP-ENC-OUT
              MOVE 0 TO LP-ENC-OUTLEN
              MOVE 1 TO LP-ENC-I
              PERFORM UNTIL LP-ENC-I > LP-ENC-TMPLEN
                 MOVE 0 TO LP-ENC-FOUND
                 IF LP-ENC-I + LP-ENC-PREFIXLEN - 1 <= LP-ENC-TMPLEN
                    IF LP-ENC-TMP(LP-ENC-I:LP-ENC-PREFIXLEN) =
                       LP-ENC-PREFIX(1:LP-ENC-PREFIXLEN)
                       MOVE 1 TO LP-ENC-FOUND
                    END-IF
                 END-IF
                 IF LP-ENC-FOUND = 1
                    IF LP-ENC-OUTLEN + LP-ENC-PREFIXLEN + 1 > 1048576
                       MOVE 1 TO LP-ENC-ERR
                       EXIT PERFORM
                    END-IF
                    MOVE "<\" TO LP-ENC-OUT(LP-ENC-OUTLEN + 1:2)
                    ADD 2 TO LP-ENC-OUTLEN
                    COMPUTE LP-N = LP-ENC-PREFIXLEN - 1
                    MOVE LP-ENC-PREFIX(2:LP-N)
                      TO LP-ENC-OUT(LP-ENC-OUTLEN + 1:LP-N)
                    ADD LP-N TO LP-ENC-OUTLEN
                    ADD LP-ENC-PREFIXLEN TO LP-ENC-I
                 ELSE
                    IF LP-ENC-OUTLEN + 1 > 1048576
                       MOVE 1 TO LP-ENC-ERR
                       EXIT PERFORM
                    END-IF
                    MOVE LP-ENC-TMP(LP-ENC-I:1)
                      TO LP-ENC-OUT(LP-ENC-OUTLEN + 1:1)
                    ADD 1 TO LP-ENC-OUTLEN
                    ADD 1 TO LP-ENC-I
                 END-IF
              END-PERFORM
              IF LP-ENC-ERR = 1
                 EXIT PERFORM
              END-IF
              MOVE LP-ENC-OUT(1:LP-ENC-OUTLEN)
                TO LP-ENC-TMP(1:LP-ENC-OUTLEN)
              MOVE LP-ENC-OUTLEN TO LP-ENC-TMPLEN
              ADD 1 TO LP-ENC-PHASE
           END-PERFORM
           IF LP-ENC-ERR = 1
              MOVE 1 TO LP-FAIL
              MOVE "resource_limit: quoted material too large"
                TO LP-ERRBUF
              EXIT PARAGRAPH
           END-IF
           IF LP-ENC-TMPLEN + 2 * LP-ENC-TAGLEN +
              LP-ENC-ATTRLEN + 7 > 1048576
              MOVE 1 TO LP-FAIL
              MOVE "resource_limit: quoted material too large"
                TO LP-ERRBUF
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO LP-ENC-OUT
           MOVE 1 TO LP-ENC-N
           MOVE "<" TO LP-ENC-OUT(LP-ENC-N:1)
           ADD 1 TO LP-ENC-N
           IF LP-ENC-TAGLEN > 0
              MOVE LP-ENC-TAG(1:LP-ENC-TAGLEN)
                TO LP-ENC-OUT(LP-ENC-N:LP-ENC-TAGLEN)
              ADD LP-ENC-TAGLEN TO LP-ENC-N
           END-IF
           IF LP-ENC-ATTRLEN > 0
              MOVE LP-ENC-ATTR(1:LP-ENC-ATTRLEN)
                TO LP-ENC-OUT(LP-ENC-N:LP-ENC-ATTRLEN)
              ADD LP-ENC-ATTRLEN TO LP-ENC-N
           END-IF
           MOVE ">" TO LP-ENC-OUT(LP-ENC-N:1)
           ADD 1 TO LP-ENC-N
           MOVE X"0A" TO LP-ENC-OUT(LP-ENC-N:1)
           ADD 1 TO LP-ENC-N
           IF LP-ENC-TMPLEN > 0
              MOVE LP-ENC-TMP(1:LP-ENC-TMPLEN)
                TO LP-ENC-OUT(LP-ENC-N:LP-ENC-TMPLEN)
              ADD LP-ENC-TMPLEN TO LP-ENC-N
           END-IF
           MOVE X"0A" TO LP-ENC-OUT(LP-ENC-N:1)
           ADD 1 TO LP-ENC-N
           MOVE "</" TO LP-ENC-OUT(LP-ENC-N:2)
           ADD 2 TO LP-ENC-N
           IF LP-ENC-TAGLEN > 0
              MOVE LP-ENC-TAG(1:LP-ENC-TAGLEN)
                TO LP-ENC-OUT(LP-ENC-N:LP-ENC-TAGLEN)
              ADD LP-ENC-TAGLEN TO LP-ENC-N
           END-IF
           MOVE ">" TO LP-ENC-OUT(LP-ENC-N:1)
           ADD 1 TO LP-ENC-N
           COMPUTE LP-ENC-OUTLEN = LP-ENC-N - 1.

       LP-EMIT-JOBS.
           PERFORM LP-OUT-RESET
           MOVE "[" TO LP-LIT
           PERFORM LP-OUT-LIT
           PERFORM VARYING LP-I FROM 1 BY 1 UNTIL LP-I > LP-JOB-COUNT
              IF LP-I > 1
                 MOVE "," TO LP-LIT
                 PERFORM LP-OUT-LIT
              END-IF
              MOVE '{"lead":' TO LP-LIT
              PERFORM LP-OUT-LIT
              MOVE SPACES TO LP-STR
              MOVE LP-LEAD-DIRLEN TO LP-STRLEN
              IF LP-LEAD-DIRLEN > 0
                 MOVE LP-LEAD-DIR(1:LP-LEAD-DIRLEN)
                   TO LP-STR(1:LP-LEAD-DIRLEN)
              END-IF
              PERFORM LP-OUT-STR
              MOVE ',"role":' TO LP-LIT
              PERFORM LP-OUT-LIT
              MOVE SPACES TO LP-STR
              MOVE LP-J-ROLELEN(LP-I) TO LP-STRLEN
              IF LP-J-ROLELEN(LP-I) > 0
                 MOVE LP-J-ROLE(LP-I)(1:LP-J-ROLELEN(LP-I))
                   TO LP-STR(1:LP-J-ROLELEN(LP-I))
              END-IF
              PERFORM LP-OUT-STR
              MOVE ',"lead_role":' TO LP-LIT
              PERFORM LP-OUT-LIT
              MOVE SPACES TO LP-STR
              MOVE LP-J-LEAD-ROLELEN(LP-I) TO LP-STRLEN
              IF LP-J-LEAD-ROLELEN(LP-I) > 0
                 MOVE LP-J-LEAD-ROLE(LP-I)
                   (1:LP-J-LEAD-ROLELEN(LP-I))
                   TO LP-STR(1:LP-J-LEAD-ROLELEN(LP-I))
              END-IF
              PERFORM LP-OUT-STR
              MOVE ',"given":' TO LP-LIT
              PERFORM LP-OUT-LIT
              IF LP-J-GIVEN-PRESENT(LP-I) = 1
                 MOVE SPACES TO LP-STR
                 MOVE LP-J-GIVEN-LEN(LP-I) TO LP-STRLEN
                 IF LP-J-GIVEN-LEN(LP-I) > 0
                    MOVE LP-GIVEN-POOL(LP-J-GIVEN-OFF(LP-I):
                      LP-J-GIVEN-LEN(LP-I))
                      TO LP-STR(1:LP-J-GIVEN-LEN(LP-I))
                 END-IF
                 PERFORM LP-OUT-STR
              ELSE
                 MOVE "null" TO LP-LIT
                 PERFORM LP-OUT-LIT
              END-IF
              MOVE ',"name":' TO LP-LIT
              PERFORM LP-OUT-LIT
              MOVE SPACES TO LP-STR
              MOVE LP-J-NAMELEN(LP-I) TO LP-STRLEN
              IF LP-J-NAMELEN(LP-I) > 0
                 MOVE LP-J-NAME(LP-I)(1:LP-J-NAMELEN(LP-I))
                   TO LP-STR(1:LP-J-NAMELEN(LP-I))
              END-IF
              PERFORM LP-OUT-STR
              MOVE ',"task":' TO LP-LIT
              PERFORM LP-OUT-LIT
              MOVE SPACES TO LP-STR
              MOVE LP-J-TASK-LEN(LP-I) TO LP-STRLEN
              IF LP-J-TASK-LEN(LP-I) > 0
                 MOVE LP-TASK-POOL(LP-J-TASK-OFF(LP-I):
                   LP-J-TASK-LEN(LP-I))
                   TO LP-STR(1:LP-J-TASK-LEN(LP-I))
              END-IF
              PERFORM LP-OUT-STR
              MOVE ',"route":' TO LP-LIT
              PERFORM LP-OUT-LIT
              IF LP-J-ROUTE-PRESENT(LP-I) = 1
                 MOVE SPACES TO LP-STR
                 MOVE LP-J-ROUTELEN(LP-I) TO LP-STRLEN
                 IF LP-J-ROUTELEN(LP-I) > 0
                    MOVE LP-J-ROUTE(LP-I)(1:LP-J-ROUTELEN(LP-I))
                      TO LP-STR(1:LP-J-ROUTELEN(LP-I))
                 END-IF
                 PERFORM LP-OUT-STR
              ELSE
                 MOVE "null" TO LP-LIT
                 PERFORM LP-OUT-LIT
              END-IF
              MOVE ',"effort":' TO LP-LIT
              PERFORM LP-OUT-LIT
              IF LP-J-EFFORT-PRESENT(LP-I) = 1
                 MOVE SPACES TO LP-STR
                 MOVE LP-J-EFFORTLEN(LP-I) TO LP-STRLEN
                 IF LP-J-EFFORTLEN(LP-I) > 0
                    MOVE LP-J-EFFORT(LP-I)
                      (1:LP-J-EFFORTLEN(LP-I))
                      TO LP-STR(1:LP-J-EFFORTLEN(LP-I))
                 END-IF
                 PERFORM LP-OUT-STR
              ELSE
                 MOVE "null" TO LP-LIT
                 PERFORM LP-OUT-LIT
              END-IF
              MOVE ',"changes":' TO LP-LIT
              PERFORM LP-OUT-LIT
              IF LP-J-CHANGES(LP-I) = 1
                 MOVE "true" TO LP-LIT
              ELSE
                 MOVE "false" TO LP-LIT
              END-IF
              PERFORM LP-OUT-LIT
              MOVE ',"web":false,"offers":[],"search":false' TO LP-LIT
              PERFORM LP-OUT-LIT
              MOVE ',"searches":0,"requests":' TO LP-LIT
              PERFORM LP-OUT-LIT
              MOVE LP-J-REQUESTS(LP-I) TO LP-VAL
              PERFORM LP-OUT-INT
              MOVE ',"tool_calls":' TO LP-LIT
              PERFORM LP-OUT-LIT
              IF LP-J-TOOL-PRESENT(LP-I) = 1
                 MOVE LP-J-TOOL(LP-I) TO LP-VAL
                 PERFORM LP-OUT-INT
              ELSE
                 MOVE "null" TO LP-LIT
                 PERFORM LP-OUT-LIT
              END-IF
              MOVE ',"max_concurrency":' TO LP-LIT
              PERFORM LP-OUT-LIT
              MOVE LP-J-CONC(LP-I) TO LP-VAL
              PERFORM LP-OUT-INT
              MOVE ',"seconds":' TO LP-LIT
              PERFORM LP-OUT-LIT
              MOVE LP-J-SECONDS(LP-I) TO LP-VAL
              PERFORM LP-OUT-INT
              MOVE ',"accept_unknown_cost":' TO LP-LIT
              PERFORM LP-OUT-LIT
              IF LP-ACCEPT-UNKNOWN = 1
                 MOVE "true" TO LP-LIT
              ELSE
                 MOVE "false" TO LP-LIT
              END-IF
              PERFORM LP-OUT-LIT
              MOVE ',"by_user":' TO LP-LIT
              PERFORM LP-OUT-LIT
              IF LP-BY-USER-IN = 1
                 MOVE "true" TO LP-LIT
              ELSE
                 MOVE "false" TO LP-LIT
              END-IF
              PERFORM LP-OUT-LIT
              MOVE ',"route_explicit":' TO LP-LIT
              PERFORM LP-OUT-LIT
              IF LP-J-ROUTE-EXPLICIT(LP-I) = 1
                 MOVE "true" TO LP-LIT
              ELSE
                 MOVE "false" TO LP-LIT
              END-IF
              PERFORM LP-OUT-LIT
              MOVE "}" TO LP-LIT
              PERFORM LP-OUT-LIT
           END-PERFORM
           MOVE "]" TO LP-LIT
           PERFORM LP-OUT-LIT
           IF LP-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF LP-OUTLEN > 4194304
              MOVE 1 TO LP-FAIL
              MOVE "resource_limit: prepared jobs too large"
                TO LP-ERRBUF
              EXIT PARAGRAPH
           END-IF
           MOVE LP-OUTLEN TO LP-JOBSLEN.

       LP-EMIT-WORKER-JOBS.
           CALL "sp_getpid" USING LP-WORKER-PID RETURNING LP-RC
           PERFORM LP-OUT-RESET
           MOVE "[" TO LP-LIT
           PERFORM LP-OUT-LIT
           PERFORM VARYING LP-I FROM 1 BY 1 UNTIL LP-I > LP-JOB-COUNT
              IF LP-I > 1
                 MOVE "," TO LP-LIT
                 PERFORM LP-OUT-LIT
              END-IF
              MOVE '{"lead":' TO LP-LIT
              PERFORM LP-OUT-LIT
              MOVE SPACES TO LP-STR
              MOVE LP-LEAD-DIRLEN TO LP-STRLEN
              IF LP-LEAD-DIRLEN > 0
                 MOVE LP-LEAD-DIR(1:LP-LEAD-DIRLEN)
                   TO LP-STR(1:LP-LEAD-DIRLEN)
              END-IF
              PERFORM LP-OUT-STR
              MOVE ',"pid":' TO LP-LIT
              PERFORM LP-OUT-LIT
              MOVE LP-WORKER-PID TO LP-VAL
              PERFORM LP-OUT-INT
              MOVE ',"role":' TO LP-LIT
              PERFORM LP-OUT-LIT
              MOVE SPACES TO LP-STR
              MOVE LP-J-ROLELEN(LP-I) TO LP-STRLEN
              IF LP-J-ROLELEN(LP-I) > 0
                 MOVE LP-J-ROLE(LP-I)(1:LP-J-ROLELEN(LP-I))
                   TO LP-STR(1:LP-J-ROLELEN(LP-I))
              END-IF
              PERFORM LP-OUT-STR
              MOVE ',"lead_role":' TO LP-LIT
              PERFORM LP-OUT-LIT
              MOVE SPACES TO LP-STR
              MOVE LP-J-LEAD-ROLELEN(LP-I) TO LP-STRLEN
              IF LP-J-LEAD-ROLELEN(LP-I) > 0
                 MOVE LP-J-LEAD-ROLE(LP-I)
                   (1:LP-J-LEAD-ROLELEN(LP-I))
                   TO LP-STR(1:LP-J-LEAD-ROLELEN(LP-I))
              END-IF
              PERFORM LP-OUT-STR
              MOVE ',"name":' TO LP-LIT
              PERFORM LP-OUT-LIT
              MOVE SPACES TO LP-STR
              MOVE LP-J-NAMELEN(LP-I) TO LP-STRLEN
              IF LP-J-NAMELEN(LP-I) > 0
                 MOVE LP-J-NAME(LP-I)(1:LP-J-NAMELEN(LP-I))
                   TO LP-STR(1:LP-J-NAMELEN(LP-I))
              END-IF
              PERFORM LP-OUT-STR
              MOVE ',"task":' TO LP-LIT
              PERFORM LP-OUT-LIT
              MOVE SPACES TO LP-STR
              MOVE LP-J-TASK-LEN(LP-I) TO LP-STRLEN
              IF LP-J-TASK-LEN(LP-I) > 0
                 MOVE LP-TASK-POOL(LP-J-TASK-OFF(LP-I):
                   LP-J-TASK-LEN(LP-I))
                   TO LP-STR(1:LP-J-TASK-LEN(LP-I))
              END-IF
              PERFORM LP-OUT-STR
              MOVE ',"given":' TO LP-LIT
              PERFORM LP-OUT-LIT
              IF LP-J-GIVEN-PRESENT(LP-I) = 1
                 MOVE SPACES TO LP-STR
                 MOVE LP-J-GIVEN-LEN(LP-I) TO LP-STRLEN
                 IF LP-J-GIVEN-LEN(LP-I) > 0
                    MOVE LP-GIVEN-POOL(LP-J-GIVEN-OFF(LP-I):
                      LP-J-GIVEN-LEN(LP-I))
                      TO LP-STR(1:LP-J-GIVEN-LEN(LP-I))
                 END-IF
                 PERFORM LP-OUT-STR
              ELSE
                 MOVE "null" TO LP-LIT
                 PERFORM LP-OUT-LIT
              END-IF
              MOVE ',"route_name":' TO LP-LIT
              PERFORM LP-OUT-LIT
              IF LP-J-ROUTE-PRESENT(LP-I) = 1
                 MOVE SPACES TO LP-STR
                 MOVE LP-J-ROUTELEN(LP-I) TO LP-STRLEN
                 IF LP-J-ROUTELEN(LP-I) > 0
                    MOVE LP-J-ROUTE(LP-I)(1:LP-J-ROUTELEN(LP-I))
                      TO LP-STR(1:LP-J-ROUTELEN(LP-I))
                 END-IF
                 PERFORM LP-OUT-STR
              ELSE
                 MOVE "null" TO LP-LIT
                 PERFORM LP-OUT-LIT
              END-IF
              MOVE ',"effort":' TO LP-LIT
              PERFORM LP-OUT-LIT
              IF LP-J-EFFORT-PRESENT(LP-I) = 1
                 MOVE SPACES TO LP-STR
                 MOVE LP-J-EFFORTLEN(LP-I) TO LP-STRLEN
                 IF LP-J-EFFORTLEN(LP-I) > 0
                    MOVE LP-J-EFFORT(LP-I)
                      (1:LP-J-EFFORTLEN(LP-I))
                      TO LP-STR(1:LP-J-EFFORTLEN(LP-I))
                 END-IF
                 PERFORM LP-OUT-STR
              ELSE
                 MOVE "null" TO LP-LIT
                 PERFORM LP-OUT-LIT
              END-IF
              MOVE ',"changes":' TO LP-LIT
              PERFORM LP-OUT-LIT
              IF LP-J-CHANGES(LP-I) = 1
                 MOVE "true" TO LP-LIT
              ELSE
                 MOVE "false" TO LP-LIT
              END-IF
              PERFORM LP-OUT-LIT
              MOVE ',"web":false,"offers":[],"search":false' TO LP-LIT
              PERFORM LP-OUT-LIT
              MOVE ',"searches":0,"requests":' TO LP-LIT
              PERFORM LP-OUT-LIT
              MOVE LP-J-REQUESTS(LP-I) TO LP-VAL
              PERFORM LP-OUT-INT
              MOVE ',"tool_calls":' TO LP-LIT
              PERFORM LP-OUT-LIT
              IF LP-J-TOOL-PRESENT(LP-I) = 1
                 MOVE LP-J-TOOL(LP-I) TO LP-VAL
                 PERFORM LP-OUT-INT
              ELSE
                 MOVE "null" TO LP-LIT
                 PERFORM LP-OUT-LIT
              END-IF
              MOVE ',"max_concurrency":' TO LP-LIT
              PERFORM LP-OUT-LIT
              MOVE LP-J-CONC(LP-I) TO LP-VAL
              PERFORM LP-OUT-INT
              MOVE ',"seconds":' TO LP-LIT
              PERFORM LP-OUT-LIT
              MOVE LP-J-SECONDS(LP-I) TO LP-VAL
              PERFORM LP-OUT-INT
              MOVE ',"accept_unknown_cost":' TO LP-LIT
              PERFORM LP-OUT-LIT
              IF LP-ACCEPT-UNKNOWN = 1
                 MOVE "true" TO LP-LIT
              ELSE
                 MOVE "false" TO LP-LIT
              END-IF
              PERFORM LP-OUT-LIT
              MOVE ',"by_user":' TO LP-LIT
              PERFORM LP-OUT-LIT
              IF LP-BY-USER-IN = 1
                 MOVE "true" TO LP-LIT
              ELSE
                 MOVE "false" TO LP-LIT
              END-IF
              PERFORM LP-OUT-LIT
              MOVE ',"route_explicit":' TO LP-LIT
              PERFORM LP-OUT-LIT
              IF LP-J-ROUTE-EXPLICIT(LP-I) = 1
                 MOVE "true" TO LP-LIT
              ELSE
                 MOVE "false" TO LP-LIT
              END-IF
              PERFORM LP-OUT-LIT
              MOVE ',"folder":' TO LP-LIT
              PERFORM LP-OUT-LIT
              MOVE SPACES TO LP-STR
              MOVE LP-FOLDERLEN TO LP-STRLEN
              IF LP-FOLDERLEN > 0
                 MOVE LP-FOLDER(1:LP-FOLDERLEN)
                   TO LP-STR(1:LP-FOLDERLEN)
              END-IF
              PERFORM LP-OUT-STR
              MOVE ',"config_dir":' TO LP-LIT
              PERFORM LP-OUT-LIT
              MOVE SPACES TO LP-STR
              MOVE LP-CONFIG-DIRLEN TO LP-STRLEN
              IF LP-CONFIG-DIRLEN > 0
                 MOVE LP-CONFIG-DIR(1:LP-CONFIG-DIRLEN)
                   TO LP-STR(1:LP-CONFIG-DIRLEN)
              END-IF
              PERFORM LP-OUT-STR
              MOVE "}" TO LP-LIT
              PERFORM LP-OUT-LIT
           END-PERFORM
           MOVE "]" TO LP-LIT
           PERFORM LP-OUT-LIT
           IF LP-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE LP-OUTLEN TO LP-JOBSLEN.

       LP-OUT-RESET.
           MOVE 0 TO LP-OUTLEN
           MOVE SPACES TO LP-JOBSBUF.

       LP-OUT-RAW.
           IF LP-OUTLEN + LP-STRLEN > LP-OUTMAX
              MOVE 1 TO LP-FAIL
              MOVE "resource_limit: prepared jobs too large"
                TO LP-ERRBUF
              EXIT PARAGRAPH
           END-IF
           IF LP-STRLEN > 0
              MOVE LP-STR(1:LP-STRLEN)
                TO LP-JOBSBUF(LP-OUTLEN + 1:LP-STRLEN)
              ADD LP-STRLEN TO LP-OUTLEN
           END-IF.

       LP-OUT-LIT.
           MOVE 0 TO LP-LITLEN
           PERFORM VARYING LP-OUT-J FROM 8192 BY -1
              UNTIL LP-OUT-J < 1
              IF LP-LIT(LP-OUT-J:1) NOT = SPACE
                 MOVE LP-OUT-J TO LP-LITLEN
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF LP-LITLEN = 0
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO LP-STR
           MOVE LP-LIT(1:LP-LITLEN) TO LP-STR(1:LP-LITLEN)
           MOVE LP-LITLEN TO LP-STRLEN
           PERFORM LP-OUT-RAW.

       LP-OUT-STR.
           CALL "JSON-ESCAPE" USING LP-STR LP-STRLEN LP-ESC
             LP-ESC-MAX LP-ESCLEN LP-JERR
           IF LP-JERR NOT = SPACES
              MOVE 1 TO LP-FAIL
              MOVE "resource_limit: prepared jobs too large"
                TO LP-ERRBUF
              EXIT PARAGRAPH
           END-IF
           IF LP-OUTLEN + LP-ESCLEN + 2 > LP-OUTMAX
              MOVE 1 TO LP-FAIL
              MOVE "resource_limit: prepared jobs too large"
                TO LP-ERRBUF
              EXIT PARAGRAPH
           END-IF
           MOVE '"' TO LP-JOBSBUF(LP-OUTLEN + 1:1)
           ADD 1 TO LP-OUTLEN
           IF LP-ESCLEN > 0
              MOVE LP-ESC(1:LP-ESCLEN)
                TO LP-JOBSBUF(LP-OUTLEN + 1:LP-ESCLEN)
              ADD LP-ESCLEN TO LP-OUTLEN
           END-IF
           MOVE '"' TO LP-JOBSBUF(LP-OUTLEN + 1:1)
           ADD 1 TO LP-OUTLEN.

       LP-OUT-INT.
           MOVE LP-VAL TO LP-FMT-VAL
           PERFORM LP-FMT-NUM
           MOVE SPACES TO LP-STR
           IF LP-FMT-SLEN > 0
              MOVE LP-FMT-S(1:LP-FMT-SLEN)
                TO LP-STR(1:LP-FMT-SLEN)
           END-IF
           MOVE LP-FMT-SLEN TO LP-STRLEN
           PERFORM LP-OUT-RAW.

       LP-END-STUB.
           EXIT.
       END PROGRAM DELEGATE-PREPARE-PROGRAM.
