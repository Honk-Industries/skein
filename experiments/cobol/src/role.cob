       IDENTIFICATION DIVISION.
       PROGRAM-ID. ROLE.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 R-CAP-JSON PIC S9(9) COMP-5 VALUE 65536.
       01 R-CAP-OUT PIC S9(9) COMP-5 VALUE 1048576.
       01 R-CAP-JOIN PIC S9(9) COMP-5 VALUE 131200.
       01 R-MAX-LIST PIC S9(9) COMP-5 VALUE 64.
       01 R-MAX-VIEW PIC S9(9) COMP-5 VALUE 32.
       01 R-SRC PIC X(65536).
       01 R-SRCLEN PIC S9(9) COMP-5.
       01 R-STR PIC X(1048576).
       01 R-STRLEN PIC S9(9) COMP-5.
       01 R-OUT PIC X(1048576).
       01 R-OUTLEN PIC S9(9) COMP-5.
       01 R-OUTMAX PIC S9(9) COMP-5 VALUE 1048576.
       01 R-ESC PIC X(1048576).
       01 R-ESCLEN PIC S9(9) COMP-5.
       01 R-ERR PIC X(512).
       01 R-ERR2 PIC X(512).
       01 R-MSG PIC X(512).
       01 R-BADTEXT PIC X(512).
       01 R-LIT PIC X(512).
       01 R-JERR PIC X(32).
       01 R-JERRPOS PIC S9(9) COMP-5.
       01 R-FAIL PIC S9(4) COMP-5.
       01 R-RC PIC S9(9) COMP-5.
       01 R-I PIC S9(9) COMP-5.
       01 R-J PIC S9(9) COMP-5.
       01 R-K PIC S9(9) COMP-5.
       01 R-N PIC S9(9) COMP-5.
       01 R-W PIC S9(9) COMP-5.
       01 R-ROOT PIC S9(9) COMP-5.
       01 R-CHILD PIC S9(9) COMP-5.
       01 R-CHILD2 PIC S9(9) COMP-5.
       01 R-TYPE PIC S9(9) COMP-5.
       01 R-CNT PIC S9(9) COMP-5.
       01 R-OBJCNT PIC S9(9) COMP-5.
       01 R-SUBCNT PIC S9(9) COMP-5.
       01 R-CNI PIC S9(9) COMP-5.
       01 R-LITI PIC S9(9) COMP-5.
       01 R-CMPI PIC S9(9) COMP-5.
       01 R-VI PIC S9(9) COMP-5.
       01 R-ARI PIC S9(9) COMP-5.
       01 R-PAI PIC S9(9) COMP-5.
       01 R-NL PIC S9(9) COMP-5.
       01 R-SORT-STOP PIC S9(4) COMP-5.
       01 R-ITEM PIC S9(9) COMP-5.
       01 R-OK PIC S9(9) COMP-5.
       01 R-VAL PIC S9(18) COMP-5.
       01 R-VAL2 PIC S9(18) COMP-5.
       01 R-VAL3 PIC S9(18) COMP-5.
       01 R-KEY PIC X(256).
       01 R-KEYLEN PIC S9(9) COMP-5.
       01 R-FMT-D PIC Z(17)9.
       01 R-FMT-X PIC X(18).
       01 R-BOOL PIC S9(4) COMP-5.
       01 R-OPT-STATE PIC S9(4) COMP-5.
       01 R-OPT-VAL PIC S9(4) COMP-5.
       01 R-LIST-STATE PIC S9(4) COMP-5.
       01 R-LIST-COUNT PIC S9(9) COMP-5.
       01 R-LIST-DEST PIC S9(9) COMP-5.
       01 R-LIST-TABLE.
          05 R-LT OCCURS 64.
             10 R-LT-TEXT PIC X(256).
             10 R-LT-LEN PIC S9(9) COMP-5.
       01 R-PL-COUNT PIC S9(9) COMP-5.
       01 R-PL-TABLE.
          05 R-PL OCCURS 32.
             10 R-PL-TEXT PIC X(4096).
             10 R-PL-LEN PIC S9(9) COMP-5.
       01 R-PARSE-FAIL PIC S9(4) COMP-5.
       01 R-PARSE-ERR PIC X(512).
       01 R-CN-WHAT PIC X(64).
       01 R-CN-WHATLEN PIC S9(9) COMP-5.
       01 R-CN-NAME PIC X(256).
       01 R-CN-NAMELEN PIC S9(9) COMP-5.
       01 R-CN-ERR PIC X(512).
       01 R-CN-OK PIC S9(4) COMP-5.
       01 R-CONFIG PIC X(4096).
       01 R-CONFIGLEN PIC S9(9) COMP-5.
       01 R-HERE PIC X(4096).
       01 R-HERELEN PIC S9(9) COMP-5.
       01 R-NAME PIC X(256).
       01 R-NAMELEN PIC S9(9) COMP-5.
       01 R-PATH PIC X(4096).
       01 R-PATHLEN PIC S9(9) COMP-5.
       01 R-PATH2 PIC X(4096).
       01 R-PATH2LEN PIC S9(9) COMP-5.
       01 R-PATH3 PIC X(4096).
       01 R-PATH3LEN PIC S9(9) COMP-5.
       01 R-REAL PIC X(4096).
       01 R-REALLEN PIC S9(9) COMP-5.
       01 R-FOLDER PIC X(4096).
       01 R-FOLDERLEN PIC S9(9) COMP-5.
       01 R-PROJ-ROLES PIC X(4096).
       01 R-PROJ-ROLEN PIC S9(9) COMP-5.
       01 R-PROJ-FOUND PIC S9(4) COMP-5.
       01 R-JB PIC X(4096).
       01 R-JBLEN PIC S9(9) COMP-5.
       01 R-JS PIC X(4096).
       01 R-JSLEN PIC S9(9) COMP-5.
       01 R-JOIN PIC X(4096).
       01 R-JOINLEN PIC S9(9) COMP-5.
       01 R-ANC-TABLE.
          05 R-ANC OCCURS 128.
             10 R-ANC-PATH PIC X(4096).
             10 R-ANC-LEN PIC S9(9) COMP-5.
       01 R-ANC-COUNT PIC S9(9) COMP-5.
       01 R-GIT-FOUND PIC S9(4) COMP-5.
       01 R-LOOP PIC S9(4) COMP-5.
       01 R-EXISTS PIC S9(9) COMP-5.
       01 R-ISDIR PIC S9(9) COMP-5.
       01 R-SHORT PIC X(4096).
       01 R-SHORTLEN PIC S9(9) COMP-5.
       01 R-IO-TEXT PIC X(128).
       01 R-IO-TEXTLEN PIC S9(9) COMP-5.
       01 R-HOME-ENV PIC X(4096).
       01 R-HOME-ENVLEN PIC S9(9) COMP-5.
       01 R-HOME-OWN PIC X(4096).
       01 R-HOME-OWNLEN PIC S9(9) COMP-5.
       01 R-USER PIC X(256).
       01 R-USERLEN PIC S9(9) COMP-5.
       01 R-EX-PATH PIC X(4096).
       01 R-EX-PATHLEN PIC S9(9) COMP-5.
       01 R-EX-REAL PIC X(4096).
       01 R-EX-REALLEN PIC S9(9) COMP-5.
       01 R-EXCLUDED PIC S9(4) COMP-5.
       01 R-HOMES-TABLE.
          05 R-HM OCCURS 2.
             10 R-HM-PATH PIC X(4096).
             10 R-HM-LEN PIC S9(9) COMP-5.
       01 R-OWNPLACES-TABLE.
          05 R-OP OCCURS 4.
             10 R-OP-PATH PIC X(4096).
             10 R-OP-LEN PIC S9(9) COMP-5.
       01 R-PREFIX-FLAG PIC S9(4) COMP-5.
       01 R-PA PIC X(4096).
       01 R-PALEN PIC S9(9) COMP-5.
       01 R-PB PIC X(4096).
       01 R-PBLEN PIC S9(9) COMP-5.
       01 R-TIN PIC X(65536).
       01 R-TIN2 PIC X(65536).
       01 R-TIN2LEN PIC S9(9) COMP-5.
       01 R-TINLEN PIC S9(9) COMP-5.
       01 R-TOUT PIC X(65536).
       01 R-TOUTLEN PIC S9(9) COMP-5.
       01 R-WS-FLAG PIC S9(4) COMP-5.
       01 R-TMP-PATH PIC X(4096).
       01 R-TMP-PATHLEN PIC S9(9) COMP-5.
       01 R-BI-INDEX PIC S9(9) COMP-5.
       01 R-ISBUILTIN PIC S9(4) COMP-5.
       01 R-OWN-RAW PIC X(65536).
       01 R-OWN-RAWLEN PIC S9(9) COMP-5.
       01 R-OWN-RAW-PRESENT PIC S9(4) COMP-5.
       01 R-OWN-MD PIC X(65536).
       01 R-OWN-MDLEN PIC S9(9) COMP-5.
       01 R-OWN-MD-PRESENT PIC S9(4) COMP-5.
       01 R-FILES.
          05 R-FL OCCURS 8.
             10 R-FL-PATH PIC X(4096).
             10 R-FL-LEN PIC S9(9) COMP-5.
       01 R-FILES-COUNT PIC S9(9) COMP-5.
       01 R-SAVED-FILES.
          05 R-SF OCCURS 8.
             10 R-SF-PATH PIC X(4096).
             10 R-SF-LEN PIC S9(9) COMP-5.
       01 R-SAVED-COUNT PIC S9(9) COMP-5.
       01 R-FINAL-FILES.
          05 R-FF OCCURS 8.
             10 R-FF-PATH PIC X(4096).
             10 R-FF-LEN PIC S9(9) COMP-5.
       01 R-FINAL-COUNT PIC S9(9) COMP-5.
       01 R-FR-KIND PIC S9(9) COMP-5.
       01 R-FR-FOUND PIC S9(4) COMP-5.
       01 R-FR-FOLDER PIC X(4096).
       01 R-FR-FOLDERLEN PIC S9(9) COMP-5.
       01 R-FR-NAME PIC X(256).
       01 R-FR-NAMELEN PIC S9(9) COMP-5.
       01 R-READ-LEN PIC S9(9) COMP-5.
       01 R-READ-STATUS PIC S9(9) COMP-5.
       01 R-READ-ERRNO PIC S9(9) COMP-5.
       01 R-FROM PIC X(8).
       01 R-LIKE-TO-USE-PRESENT PIC S9(4) COMP-5.
       01 R-LIKE-TO-USE-LEN PIC S9(9) COMP-5.
       01 R-LIKE-TO-USE PIC X(256).
       01 R-FIND-SET-PRESENT PIC S9(4) COMP-5.
       01 R-EFF-SET-PRESENT PIC S9(4) COMP-5.
       01 R-OWN-ROUTES-SOME PIC S9(4) COMP-5.
       01 R-OWN-SUB-NONE PIC S9(4) COMP-5.
       01 R-OWN-PREF-NONE PIC S9(4) COMP-5.
       01 R-BLIND PIC S9(4) COMP-5.
       01 R-TITLE-PRESENT PIC S9(4) COMP-5.
       01 R-TITLE-LEN PIC S9(9) COMP-5.
       01 R-TITLE PIC X(65536).
       01 R-BODY-LEN PIC S9(9) COMP-5.
       01 R-BODY PIC X(65536).
       01 R-MD-BODY-PRESENT PIC S9(4) COMP-5.
       01 R-TOLD-PRESENT PIC S9(4) COMP-5.
       01 R-TOLD-LEN PIC S9(9) COMP-5.
       01 R-TOLD PIC X(65536).
       01 R-OWNPROMPT-PRESENT PIC S9(4) COMP-5.
       01 R-OWNPROMPT-LEN PIC S9(9) COMP-5.
       01 R-OWNPROMPT PIC X(65536).
       01 R-ABOUT-PRESENT PIC S9(4) COMP-5.
       01 R-ABOUT-LEN PIC S9(9) COMP-5.
       01 R-ABOUT PIC X(65536).
       01 R-WORDS-PRESENT PIC S9(4) COMP-5.
       01 R-WORDS-LEN PIC S9(9) COMP-5.
       01 R-WORDS PIC X(65536).
       01 R-WT-PRESENT PIC S9(4) COMP-5.
       01 R-WT-LEN PIC S9(9) COMP-5.
       01 R-WT PIC X(65536).
       01 R-FIRST-PRESENT PIC S9(4) COMP-5.
       01 R-FIRST-LEN PIC S9(9) COMP-5.
       01 R-FIRST PIC X(65536).
       01 R-SYSJOIN-PRESENT PIC S9(4) COMP-5.
       01 R-SYSJOINLEN PIC S9(9) COMP-5.
       01 R-SYSJOIN PIC X(131200).
       01 R-SYSFINAL-PRESENT PIC S9(4) COMP-5.
       01 R-SYSFINAL-LEN PIC S9(9) COMP-5.
       01 R-SYSFINAL PIC X(131200).
       01 R-DEFAULT-ROLE PIC X(8).
       01 R-R-LIKE-PRESENT PIC S9(4) COMP-5.
       01 R-R-LIKE-LEN PIC S9(9) COMP-5.
       01 R-R-LIKE PIC X(256).
       01 R-R-ABOUT-PRESENT PIC S9(4) COMP-5.
       01 R-R-ABOUT-LEN PIC S9(9) COMP-5.
       01 R-R-ABOUT PIC X(65536).
       01 R-R-SYS-PRESENT PIC S9(4) COMP-5.
       01 R-R-SYS-LEN PIC S9(9) COMP-5.
       01 R-R-SYS PIC X(131200).
       01 R-R-OWN-PRESENT PIC S9(4) COMP-5.
       01 R-R-OWN-LEN PIC S9(9) COMP-5.
       01 R-R-OWN PIC X(65536).
       01 R-R-ROUTES-COUNT PIC S9(9) COMP-5.
       01 R-R-ROUTES-TABLE.
          05 R-RR OCCURS 64.
             10 R-RR-TEXT PIC X(256).
             10 R-RR-LEN PIC S9(9) COMP-5.
       01 R-R-PREF-PRESENT PIC S9(4) COMP-5.
       01 R-R-PREF-LEN PIC S9(9) COMP-5.
       01 R-R-PREF PIC X(256).
       01 R-R-EFFORT-PRESENT PIC S9(4) COMP-5.
       01 R-R-EFFORT-LEN PIC S9(9) COMP-5.
       01 R-R-EFFORT PIC X(256).
       01 R-R-SUB-PRESENT PIC S9(4) COMP-5.
       01 R-R-SUB-COUNT PIC S9(9) COMP-5.
       01 R-R-SUB-TABLE.
          05 R-RS OCCURS 64.
             10 R-RS-TEXT PIC X(256).
             10 R-RS-LEN PIC S9(9) COMP-5.
       01 R-R-DEL-COUNT PIC S9(9) COMP-5.
       01 R-R-DEL-TABLE.
          05 R-RD OCCURS 64.
             10 R-RD-TEXT PIC X(256).
             10 R-RD-LEN PIC S9(9) COMP-5.
       01 R-R-AUTO PIC S9(4) COMP-5.
       01 R-R-DELEG-PRESENT PIC S9(4) COMP-5.
       01 R-R-DELEG-LEN PIC S9(9) COMP-5.
       01 R-R-DELEG PIC X(16).
       01 R-R-ALLOW-COUNT PIC S9(9) COMP-5.
       01 R-R-ALLOW-TABLE.
          05 R-RA OCCURS 64.
             10 R-RA-TEXT PIC X(256).
             10 R-RA-LEN PIC S9(9) COMP-5.
       01 R-R-WEB PIC S9(4) COMP-5.
       01 R-R-SEARCH-PRESENT PIC S9(4) COMP-5.
       01 R-R-SEARCH-LEN PIC S9(9) COMP-5.
       01 R-R-SEARCH PIC X(256).
       01 R-R-CLARIFY PIC S9(4) COMP-5.
       01 R-R-MCP-COUNT PIC S9(9) COMP-5.
       01 R-R-MCP-TABLE.
          05 R-RM OCCURS 64.
             10 R-RM-TEXT PIC X(256).
             10 R-RM-LEN PIC S9(9) COMP-5.
       01 R-R-TOOLS-COUNT PIC S9(9) COMP-5.
       01 R-R-TOOLS-TABLE.
          05 R-RT2 OCCURS 64.
             10 R-RT2-TEXT PIC X(256).
             10 R-RT2-LEN PIC S9(9) COMP-5.
       01 R-R-GUIDANCE PIC S9(4) COMP-5.
       01 R-R-VIEW-PRESENT PIC S9(4) COMP-5.
       01 R-R-VIEW-READ-COUNT PIC S9(9) COMP-5.
       01 R-R-VIEW-READ-TABLE.
          05 R-RVR OCCURS 32.
             10 R-RVR-TEXT PIC X(4096).
             10 R-RVR-LEN PIC S9(9) COMP-5.
       01 R-R-VIEW-WRITE-COUNT PIC S9(9) COMP-5.
       01 R-R-VIEW-WRITE-TABLE.
          05 R-RVW OCCURS 32.
             10 R-RVW-TEXT PIC X(4096).
             10 R-RVW-LEN PIC S9(9) COMP-5.
       01 R-R-VIEW-TIMEOUT PIC S9(18) COMP-5.
       01 R-R-VIEW-MAXOUT PIC S9(18) COMP-5.
       01 R-R-LIM-REQ PIC S9(18) COMP-5.
       01 R-R-LIM-TOOL PIC S9(18) COMP-5.
       01 R-R-LIM-WALL PIC S9(18) COMP-5.
       01 R-R-LIM-SUBREQ PIC S9(18) COMP-5.
       01 R-R-LIM-SEARCH PIC S9(18) COMP-5.
       01 R-R-LIM-CONC PIC S9(18) COMP-5.
       01 R-R-STOP-WARN-LEN PIC S9(9) COMP-5.
       01 R-R-STOP-WARN PIC X(64).
       01 R-R-STOP-USD-LEN PIC S9(9) COMP-5.
       01 R-R-STOP-USD PIC X(64).
       01 R-R-CAN-SUB PIC S9(4) COMP-5.
       01 R-R-ORIGIN PIC X(512).
       01 R-R-ORIGINLEN PIC S9(9) COMP-5.
       01 R-R-FILES-COUNT PIC S9(9) COMP-5.
       01 R-R-FILES.
          05 R-RF OCCURS 8.
             10 R-RF-PATH PIC X(4096).
             10 R-RF-LEN PIC S9(9) COMP-5.
       01 R-ARR-COUNT PIC S9(9) COMP-5.
       01 R-ARR.
          05 R-AE OCCURS 64.
             10 R-AE-TEXT PIC X(256).
             10 R-AE-LEN PIC S9(9) COMP-5.
       01 R-PATH-ARR-COUNT PIC S9(9) COMP-5.
       01 R-PATH-ARR.
          05 R-PAE OCCURS 32.
             10 R-PAE-TEXT PIC X(4096).
             10 R-PAE-LEN PIC S9(9) COMP-5.
       01 R-USER-NAMES.
          05 R-UN OCCURS 256.
             10 R-UN-TEXT PIC X(256).
             10 R-UN-LEN PIC S9(9) COMP-5.
       01 R-USER-COUNT PIC S9(9) COMP-5.
       01 R-PROJ-NAMES.
          05 R-PN OCCURS 256.
             10 R-PN-TEXT PIC X(256).
             10 R-PN-LEN PIC S9(9) COMP-5.
       01 R-PROJ-COUNT PIC S9(9) COMP-5.
       01 R-ALL-NAMES.
          05 R-AN OCCURS 256.
             10 R-AN-TEXT PIC X(256).
             10 R-AN-LEN PIC S9(9) COMP-5.
       01 R-ALL-COUNT PIC S9(9) COMP-5.
       01 R-CAND-NAMES.
          05 R-CN OCCURS 512.
             10 R-CN-TEXT PIC X(256).
             10 R-CN-LEN PIC S9(9) COMP-5.
       01 R-CAND-COUNT PIC S9(9) COMP-5.
       01 R-TMP-NAMES.
          05 R-TN OCCURS 512.
             10 R-TN-TEXT PIC X(256).
             10 R-TN-LEN PIC S9(9) COMP-5.
       01 R-TMP-COUNT PIC S9(9) COMP-5.
       01 R-DIRBUF PIC X(262144).
       01 R-DIRBUFLEN PIC S9(9) COMP-5.
       01 R-DIRBUFMAX PIC S9(9) COMP-5 VALUE 262144.
       01 R-DIRCOUNT PIC S9(9) COMP-5.
       01 R-DIROFF PIC S9(9) COMP-5.
       01 R-ENTRY-TYPE PIC X.
       01 R-ENAME PIC X(1024).
       01 R-ENAMELEN PIC S9(9) COMP-5.
       01 R-DOTPOS PIC S9(9) COMP-5.
       01 R-HAS-EXT PIC S9(4) COMP-5.
       01 R-EXT PIC X(16).
       01 R-EXTLEN PIC S9(9) COMP-5.
       01 R-STEMLEN PIC S9(9) COMP-5.
       01 R-CMP-RES PIC S9(4) COMP-5.
       01 R-CH PIC X.
       01 R-ORD PIC S9(9) COMP-5.
       01 R-CH2 PIC X.
       01 R-ORD2 PIC S9(9) COMP-5.
       01 R-HAS-ACTIVE PIC S9(4) COMP-5.
       01 R-COMMA PIC S9(4) COMP-5.
       01 R-LAYER-BLOCKED PIC S9(4) COMP-5.
       01 R-LAYER-ACTIVE PIC S9(4) COMP-5.
       01 R-LAYER-NOTE-PRESENT PIC S9(4) COMP-5.
       01 R-LAYER-NOTE PIC X(256).
       01 R-LAYER-NOTE-LEN PIC S9(9) COMP-5.
       01 R-LOOK-JSON-EXISTS PIC S9(4) COMP-5.
       01 R-TMP-COUNT2 PIC S9(9) COMP-5.
       01 R-FOUND-ANY PIC S9(4) COMP-5.
       01 R-SAVED-ERR PIC X(512).
       01 R-NAME-QUOTED PIC X(512).
       01 R-NAME-QUOTED-LEN PIC S9(9) COMP-5.
       01 R-BASE-JSON-EXPLORE PIC X(128) VALUE
          "{""like"":""look"",""effort"":""low"",""limits"":".
       01 R-BASE-JSON-EXPLORE2 PIC X(128) VALUE
          "{""max_requests"":10,""max_tool_calls"":25,".
       01 R-BASE-JSON-EXPLORE3 PIC X(128) VALUE
          """max_wall_seconds"":180}}".
       01 R-BASE-JSON-TALK PIC X(64) VALUE
          "{""like"":""look"",""view"":null}".
       01 R-BUILTIN-NAMES.
          05 FILLER PIC X(16) VALUE "audit".
          05 FILLER PIC X(16) VALUE "debug".
          05 FILLER PIC X(16) VALUE "explore".
          05 FILLER PIC X(16) VALUE "plan".
          05 FILLER PIC X(16) VALUE "research".
          05 FILLER PIC X(16) VALUE "review".
          05 FILLER PIC X(16) VALUE "talk".
          05 FILLER PIC X(16) VALUE "test".
       01 R-BUILTIN-TABLE REDEFINES R-BUILTIN-NAMES.
          05 R-BN PIC X(16) OCCURS 8.
       01 RFO.
          05 RF-LIKE-STATE PIC S9(4) COMP-5.
          05 RF-LIKE-LEN PIC S9(9) COMP-5.
          05 RF-LIKE PIC X(256).
          05 RF-ABOUT-STATE PIC S9(4) COMP-5.
          05 RF-ABOUT-LEN PIC S9(9) COMP-5.
          05 RF-ABOUT PIC X(65536).
          05 RF-ROUTES-STATE PIC S9(4) COMP-5.
          05 RF-ROUTES-COUNT PIC S9(9) COMP-5.
          05 RF-ROUTES-TABLE.
             10 RF-RT OCCURS 64.
                15 RF-RT-TEXT PIC X(256).
                15 RF-RT-LEN PIC S9(9) COMP-5.
          05 RF-PREF-STATE PIC S9(4) COMP-5.
          05 RF-PREF-LEN PIC S9(9) COMP-5.
          05 RF-PREF PIC X(256).
          05 RF-SUBAGENTS-STATE PIC S9(4) COMP-5.
          05 RF-SUBAGENTS-COUNT PIC S9(9) COMP-5.
          05 RF-SUBAGENTS-TABLE.
             10 RF-SA OCCURS 64.
                15 RF-SA-TEXT PIC X(256).
                15 RF-SA-LEN PIC S9(9) COMP-5.
          05 RF-DELEGATE-STATE PIC S9(4) COMP-5.
          05 RF-DELEGATE-COUNT PIC S9(9) COMP-5.
          05 RF-DELEGATE-TABLE.
             10 RF-DR OCCURS 64.
                15 RF-DR-TEXT PIC X(256).
                15 RF-DR-LEN PIC S9(9) COMP-5.
          05 RF-AUTO-STATE PIC S9(4) COMP-5.
          05 RF-AUTO-VAL PIC S9(4) COMP-5.
          05 RF-DELEGATION-STATE PIC S9(4) COMP-5.
          05 RF-DELEGATION-LEN PIC S9(9) COMP-5.
          05 RF-DELEGATION PIC X(16).
          05 RF-ALLOW-STATE PIC S9(4) COMP-5.
          05 RF-ALLOW-COUNT PIC S9(9) COMP-5.
          05 RF-ALLOW-TABLE.
             10 RF-AL OCCURS 64.
                15 RF-AL-TEXT PIC X(256).
                15 RF-AL-LEN PIC S9(9) COMP-5.
          05 RF-WEB-STATE PIC S9(4) COMP-5.
          05 RF-WEB-VAL PIC S9(4) COMP-5.
          05 RF-SEARCH-STATE PIC S9(4) COMP-5.
          05 RF-SEARCH-LEN PIC S9(9) COMP-5.
          05 RF-SEARCH PIC X(256).
          05 RF-CLARIFY-STATE PIC S9(4) COMP-5.
          05 RF-CLARIFY-VAL PIC S9(4) COMP-5.
          05 RF-MCP-STATE PIC S9(4) COMP-5.
          05 RF-MCP-COUNT PIC S9(9) COMP-5.
          05 RF-MCP-TABLE.
             10 RF-MC OCCURS 64.
                15 RF-MC-TEXT PIC X(256).
                15 RF-MC-LEN PIC S9(9) COMP-5.
          05 RF-TOOLS-STATE PIC S9(4) COMP-5.
          05 RF-TOOLS-COUNT PIC S9(9) COMP-5.
          05 RF-TOOLS-TABLE.
             10 RF-TL OCCURS 64.
                15 RF-TL-TEXT PIC X(256).
                15 RF-TL-LEN PIC S9(9) COMP-5.
          05 RF-GUIDANCE-STATE PIC S9(4) COMP-5.
          05 RF-GUIDANCE-VAL PIC S9(4) COMP-5.
          05 RF-SYS-STATE PIC S9(4) COMP-5.
          05 RF-SYS-LEN PIC S9(9) COMP-5.
          05 RF-SYS PIC X(65536).
          05 RF-EFFORT-STATE PIC S9(4) COMP-5.
          05 RF-EFFORT-LEN PIC S9(9) COMP-5.
          05 RF-EFFORT PIC X(256).
          05 RF-VIEW-STATE PIC S9(4) COMP-5.
          05 RF-VIEW-READ-COUNT PIC S9(9) COMP-5.
          05 RF-VIEW-READ-TABLE.
             10 RF-VR OCCURS 32.
                15 RF-VR-TEXT PIC X(4096).
                15 RF-VR-LEN PIC S9(9) COMP-5.
          05 RF-VIEW-WRITE-COUNT PIC S9(9) COMP-5.
          05 RF-VIEW-WRITE-TABLE.
             10 RF-VW OCCURS 32.
                15 RF-VW-TEXT PIC X(4096).
                15 RF-VW-LEN PIC S9(9) COMP-5.
          05 RF-VIEW-TIMEOUT PIC S9(18) COMP-5.
          05 RF-VIEW-MAXOUT PIC S9(18) COMP-5.
          05 RF-LIMITS-STATE PIC S9(4) COMP-5.
          05 RF-LIM-REQ-P PIC S9(4) COMP-5.
          05 RF-LIM-REQ PIC S9(18) COMP-5.
          05 RF-LIM-TOOL-P PIC S9(4) COMP-5.
          05 RF-LIM-TOOL PIC S9(18) COMP-5.
          05 RF-LIM-WALL-P PIC S9(4) COMP-5.
          05 RF-LIM-WALL PIC S9(18) COMP-5.
          05 RF-LIM-SUBREQ-P PIC S9(4) COMP-5.
          05 RF-LIM-SUBREQ PIC S9(18) COMP-5.
          05 RF-LIM-SEARCH-P PIC S9(4) COMP-5.
          05 RF-LIM-SEARCH PIC S9(18) COMP-5.
          05 RF-LIM-CONC-P PIC S9(4) COMP-5.
          05 RF-LIM-CONC PIC S9(18) COMP-5.
          05 RF-STOP-STATE PIC S9(4) COMP-5.
          05 RF-STOP-WARN-P PIC S9(4) COMP-5.
          05 RF-STOP-WARN-LEN PIC S9(9) COMP-5.
          05 RF-STOP-WARN PIC X(64).
          05 RF-STOP-USD-P PIC S9(4) COMP-5.
          05 RF-STOP-USD-LEN PIC S9(9) COMP-5.
          05 RF-STOP-USD PIC X(64).
       01 RBO.
          05 RB-LIKE-STATE PIC S9(4) COMP-5.
          05 RB-LIKE-LEN PIC S9(9) COMP-5.
          05 RB-LIKE PIC X(256).
          05 RB-ABOUT-STATE PIC S9(4) COMP-5.
          05 RB-ABOUT-LEN PIC S9(9) COMP-5.
          05 RB-ABOUT PIC X(65536).
          05 RB-ROUTES-STATE PIC S9(4) COMP-5.
          05 RB-ROUTES-COUNT PIC S9(9) COMP-5.
          05 RB-ROUTES-TABLE.
             10 RB-RT OCCURS 64.
                15 RB-RT-TEXT PIC X(256).
                15 RB-RT-LEN PIC S9(9) COMP-5.
          05 RB-PREF-STATE PIC S9(4) COMP-5.
          05 RB-PREF-LEN PIC S9(9) COMP-5.
          05 RB-PREF PIC X(256).
          05 RB-SUBAGENTS-STATE PIC S9(4) COMP-5.
          05 RB-SUBAGENTS-COUNT PIC S9(9) COMP-5.
          05 RB-SUBAGENTS-TABLE.
             10 RB-SA OCCURS 64.
                15 RB-SA-TEXT PIC X(256).
                15 RB-SA-LEN PIC S9(9) COMP-5.
          05 RB-DELEGATE-STATE PIC S9(4) COMP-5.
          05 RB-DELEGATE-COUNT PIC S9(9) COMP-5.
          05 RB-DELEGATE-TABLE.
             10 RB-DR OCCURS 64.
                15 RB-DR-TEXT PIC X(256).
                15 RB-DR-LEN PIC S9(9) COMP-5.
          05 RB-AUTO-STATE PIC S9(4) COMP-5.
          05 RB-AUTO-VAL PIC S9(4) COMP-5.
          05 RB-DELEGATION-STATE PIC S9(4) COMP-5.
          05 RB-DELEGATION-LEN PIC S9(9) COMP-5.
          05 RB-DELEGATION PIC X(16).
          05 RB-ALLOW-STATE PIC S9(4) COMP-5.
          05 RB-ALLOW-COUNT PIC S9(9) COMP-5.
          05 RB-ALLOW-TABLE.
             10 RB-AL OCCURS 64.
                15 RB-AL-TEXT PIC X(256).
                15 RB-AL-LEN PIC S9(9) COMP-5.
          05 RB-WEB-STATE PIC S9(4) COMP-5.
          05 RB-WEB-VAL PIC S9(4) COMP-5.
          05 RB-SEARCH-STATE PIC S9(4) COMP-5.
          05 RB-SEARCH-LEN PIC S9(9) COMP-5.
          05 RB-SEARCH PIC X(256).
          05 RB-CLARIFY-STATE PIC S9(4) COMP-5.
          05 RB-CLARIFY-VAL PIC S9(4) COMP-5.
          05 RB-MCP-STATE PIC S9(4) COMP-5.
          05 RB-MCP-COUNT PIC S9(9) COMP-5.
          05 RB-MCP-TABLE.
             10 RB-MC OCCURS 64.
                15 RB-MC-TEXT PIC X(256).
                15 RB-MC-LEN PIC S9(9) COMP-5.
          05 RB-TOOLS-STATE PIC S9(4) COMP-5.
          05 RB-TOOLS-COUNT PIC S9(9) COMP-5.
          05 RB-TOOLS-TABLE.
             10 RB-TL OCCURS 64.
                15 RB-TL-TEXT PIC X(256).
                15 RB-TL-LEN PIC S9(9) COMP-5.
          05 RB-GUIDANCE-STATE PIC S9(4) COMP-5.
          05 RB-GUIDANCE-VAL PIC S9(4) COMP-5.
          05 RB-SYS-STATE PIC S9(4) COMP-5.
          05 RB-SYS-LEN PIC S9(9) COMP-5.
          05 RB-SYS PIC X(65536).
          05 RB-EFFORT-STATE PIC S9(4) COMP-5.
          05 RB-EFFORT-LEN PIC S9(9) COMP-5.
          05 RB-EFFORT PIC X(256).
          05 RB-VIEW-STATE PIC S9(4) COMP-5.
          05 RB-VIEW-READ-COUNT PIC S9(9) COMP-5.
          05 RB-VIEW-READ-TABLE.
             10 RB-VR OCCURS 32.
                15 RB-VR-TEXT PIC X(4096).
                15 RB-VR-LEN PIC S9(9) COMP-5.
          05 RB-VIEW-WRITE-COUNT PIC S9(9) COMP-5.
          05 RB-VIEW-WRITE-TABLE.
             10 RB-VW OCCURS 32.
                15 RB-VW-TEXT PIC X(4096).
                15 RB-VW-LEN PIC S9(9) COMP-5.
          05 RB-VIEW-TIMEOUT PIC S9(18) COMP-5.
          05 RB-VIEW-MAXOUT PIC S9(18) COMP-5.
          05 RB-LIMITS-STATE PIC S9(4) COMP-5.
          05 RB-LIM-REQ-P PIC S9(4) COMP-5.
          05 RB-LIM-REQ PIC S9(18) COMP-5.
          05 RB-LIM-TOOL-P PIC S9(4) COMP-5.
          05 RB-LIM-TOOL PIC S9(18) COMP-5.
          05 RB-LIM-WALL-P PIC S9(4) COMP-5.
          05 RB-LIM-WALL PIC S9(18) COMP-5.
          05 RB-LIM-SUBREQ-P PIC S9(4) COMP-5.
          05 RB-LIM-SUBREQ PIC S9(18) COMP-5.
          05 RB-LIM-SEARCH-P PIC S9(4) COMP-5.
          05 RB-LIM-SEARCH PIC S9(18) COMP-5.
          05 RB-LIM-CONC-P PIC S9(4) COMP-5.
          05 RB-LIM-CONC PIC S9(18) COMP-5.
          05 RB-STOP-STATE PIC S9(4) COMP-5.
          05 RB-STOP-WARN-P PIC S9(4) COMP-5.
          05 RB-STOP-WARN-LEN PIC S9(9) COMP-5.
          05 RB-STOP-WARN PIC X(64).
          05 RB-STOP-USD-P PIC S9(4) COMP-5.
          05 RB-STOP-USD-LEN PIC S9(9) COMP-5.
          05 RB-STOP-USD PIC X(64).
       LINKAGE SECTION.
       01 L-WHAT PIC X(64).
       01 L-WHATLEN PIC S9(9) COMP-5.
       01 L-NAME PIC X(256).
       01 L-NAMELEN PIC S9(9) COMP-5.
       01 L-ERR PIC X(512).
       01 L-CONFIG PIC X(4096).
       01 L-CONFIGLEN PIC S9(9) COMP-5.
       01 L-HERE PIC X(4096).
       01 L-HERELEN PIC S9(9) COMP-5.
       01 L-JSON PIC X(1048576).
       01 L-JSONMAX PIC S9(9) COMP-5.
       01 L-JSONLEN PIC S9(9) COMP-5.
       01 L-PROMPT-OUT PIC X(4096).
       01 L-PROMPT-MAX PIC S9(9) COMP-5.
       01 L-PROMPT-LEN PIC S9(9) COMP-5.
       01 L-LAST-STOP-PRESENT PIC S9(4) COMP-5.
       01 L-LAST-LIMITS-PRESENT PIC S9(4) COMP-5.
       PROCEDURE DIVISION.
       ENTRY "ROLE-CHECK-NAME" USING L-WHAT L-WHATLEN L-NAME L-NAMELEN
             L-ERR.
           MOVE SPACES TO L-ERR
           MOVE L-WHAT(1:L-WHATLEN) TO R-CN-WHAT(1:L-WHATLEN)
           MOVE L-WHATLEN TO R-CN-WHATLEN
           MOVE L-NAME(1:L-NAMELEN) TO R-CN-NAME(1:L-NAMELEN)
           MOVE L-NAMELEN TO R-CN-NAMELEN
           PERFORM R-DO-CHECK-NAME
           IF R-CN-OK = 0
              MOVE R-CN-ERR TO L-ERR
           END-IF
           GOBACK.
       ENTRY "ROLE-OPEN" USING L-CONFIG L-CONFIGLEN L-NAME L-NAMELEN
             L-HERE L-HERELEN L-JSON L-JSONMAX L-JSONLEN L-ERR.
           MOVE SPACES TO L-ERR
           MOVE 0 TO L-JSONLEN
           MOVE L-CONFIG(1:L-CONFIGLEN) TO R-CONFIG(1:L-CONFIGLEN)
           MOVE L-CONFIGLEN TO R-CONFIGLEN
           MOVE L-NAME(1:L-NAMELEN) TO R-NAME(1:L-NAMELEN)
           MOVE L-NAMELEN TO R-NAMELEN
           MOVE L-HERE(1:L-HERELEN) TO R-HERE(1:L-HERELEN)
           MOVE L-HERELEN TO R-HERELEN
           PERFORM R-DO-OPEN
           IF R-FAIL = 0
              PERFORM R-BUILD-ROLE-JSON
              IF R-FAIL = 0
                 IF R-OUTLEN > L-JSONMAX
                    MOVE SPACES TO R-ERR
           STRING
           "resource_limit: canonical role JSON to" DELIMITED BY SIZE
           "o" DELIMITED BY SIZE
           " large" DELIMITED BY SIZE
           INTO R-ERR
           END-STRING
                    MOVE 1 TO R-FAIL
                 END-IF
              END-IF
           END-IF
           IF R-FAIL = 1
              MOVE R-ERR TO L-ERR
           ELSE
              MOVE R-OUT(1:R-OUTLEN) TO L-JSON(1:R-OUTLEN)
              MOVE R-OUTLEN TO L-JSONLEN
           END-IF
           GOBACK.
       ENTRY "ROLE-LIST" USING L-CONFIG L-CONFIGLEN L-HERE L-HERELEN
             L-JSON L-JSONMAX L-JSONLEN L-ERR.
           MOVE SPACES TO L-ERR
           MOVE 0 TO L-JSONLEN
           MOVE L-CONFIG(1:L-CONFIGLEN) TO R-CONFIG(1:L-CONFIGLEN)
           MOVE L-CONFIGLEN TO R-CONFIGLEN
           MOVE L-HERE(1:L-HERELEN) TO R-HERE(1:L-HERELEN)
           MOVE L-HERELEN TO R-HERELEN
           PERFORM R-DO-LIST
           IF R-FAIL = 0
              PERFORM R-BUILD-LIST-JSON
              IF R-FAIL = 0
                 IF R-OUTLEN > L-JSONMAX
                    MOVE SPACES TO R-ERR
           STRING
           "resource_limit: role list JSON too lar" DELIMITED BY SIZE
           "ge" DELIMITED BY SIZE
           INTO R-ERR
           END-STRING
                    MOVE 1 TO R-FAIL
                 END-IF
              END-IF
           END-IF
           IF R-FAIL = 1
              MOVE R-ERR TO L-ERR
           ELSE
              MOVE R-OUT(1:R-OUTLEN) TO L-JSON(1:R-OUTLEN)
              MOVE R-OUTLEN TO L-JSONLEN
           END-IF
           GOBACK.
       ENTRY "ROLE-PROJECT-ROOT" USING L-HERE L-HERELEN L-JSON
             L-JSONMAX L-JSONLEN L-ERR.
           MOVE SPACES TO L-ERR L-JSON
           MOVE 0 TO L-JSONLEN
           MOVE L-HERE(1:L-HERELEN) TO R-HERE(1:L-HERELEN)
           MOVE L-HERELEN TO R-HERELEN
           PERFORM R-PROJECT-ROLES
           IF R-PROJ-FOUND = 1 AND R-PROJ-ROLEN > 13
              COMPUTE R-N = R-PROJ-ROLEN - 13
              IF R-N <= L-JSONMAX
                 MOVE R-PROJ-ROLES(1:R-N) TO L-JSON(1:R-N)
                 MOVE R-N TO L-JSONLEN
              ELSE
                 MOVE "resource_limit: project root too long" TO L-ERR
              END-IF
           END-IF
           GOBACK.
       ENTRY "ROLE-LAST-OPTION-PRESENCE" USING L-LAST-STOP-PRESENT
             L-LAST-LIMITS-PRESENT.
           MOVE 0 TO L-LAST-STOP-PRESENT L-LAST-LIMITS-PRESENT
           IF RB-STOP-STATE = 2
              MOVE 1 TO L-LAST-STOP-PRESENT
           END-IF
           IF RB-LIMITS-STATE = 2
              MOVE 1 TO L-LAST-LIMITS-PRESENT
           END-IF
           GOBACK.
       ENTRY "ROLE-BUILT-IN-PROMPT" USING L-NAME L-NAMELEN L-PROMPT-OUT
             L-PROMPT-MAX L-PROMPT-LEN L-ERR.
           MOVE SPACES TO L-ERR
           MOVE 0 TO L-PROMPT-LEN
           CALL "sp_role_prompt" USING L-NAME L-NAMELEN L-PROMPT-OUT
             L-PROMPT-MAX L-PROMPT-LEN RETURNING R-RC
           IF R-RC NOT = 0
              MOVE SPACES TO L-ERR
           STRING
           "no built-in prompt" DELIMITED BY SIZE
           INTO L-ERR
           END-STRING
           END-IF
           GOBACK.

       R-DO-CHECK-NAME.
           MOVE SPACES TO R-CN-ERR
           MOVE 1 TO R-CN-OK
           IF R-CN-NAMELEN < 1 OR R-CN-NAMELEN > 40
              MOVE 0 TO R-CN-OK
           ELSE
              IF R-CN-NAME(1:1) = "-"
                 MOVE 0 TO R-CN-OK
              END-IF
           END-IF
           IF R-CN-OK = 1
              PERFORM VARYING R-CNI FROM 1 BY 1
                 UNTIL R-CNI > R-CN-NAMELEN OR R-CN-OK = 0
                 MOVE R-CN-NAME(R-CNI:1) TO R-CH
                 MOVE FUNCTION ORD(R-CH) TO R-ORD
                 SUBTRACT 1 FROM R-ORD
                 IF NOT ((R-ORD >= 97 AND R-ORD <= 122) OR
                    (R-ORD >= 48 AND R-ORD <= 57) OR R-ORD = 45)
                    MOVE 0 TO R-CN-OK
                 END-IF
              END-PERFORM
           END-IF
           IF R-CN-OK = 0
              MOVE SPACES TO R-CN-ERR
           STRING
           R-CN-WHAT(1:R-CN-WHATLEN) DELIMITED BY SIZE
           " """ DELIMITED BY SIZE
           R-CN-NAME(1:R-CN-NAMELEN) DELIMITED BY SIZE
           """: use only lowercase" DELIMITED BY SIZE
           " letters, digits and hyphens" DELIMITED BY SIZE
           INTO R-CN-ERR
           END-STRING
           END-IF.

       R-DO-OPEN.
           MOVE 0 TO R-FAIL
           MOVE SPACES TO R-ERR
           MOVE R-NAME(1:R-NAMELEN) TO R-CN-NAME(1:R-NAMELEN)
           MOVE R-NAMELEN TO R-CN-NAMELEN
           MOVE "role" TO R-CN-WHAT
           MOVE 4 TO R-CN-WHATLEN
           PERFORM R-DO-CHECK-NAME
           IF R-CN-OK = 0
              MOVE 1 TO R-FAIL
              MOVE R-CN-ERR TO R-ERR
           END-IF
           IF R-FAIL = 0
              PERFORM R-FIND
           END-IF
           IF R-FAIL = 0
              PERFORM R-BUILD-ROLE
           END-IF
           IF R-FAIL = 0
              PERFORM R-FILL-RESULT
           END-IF.

       R-FIND.
           MOVE 0 TO R-OWN-RAW-PRESENT R-OWN-MD-PRESENT R-FILES-COUNT
           MOVE SPACES TO R-OWN-RAW R-OWN-MD
           MOVE 0 TO R-FOUND-ANY
           MOVE 0 TO R-FR-KIND
           MOVE R-NAME(1:R-NAMELEN) TO R-FR-NAME(1:R-NAMELEN)
           MOVE R-NAMELEN TO R-FR-NAMELEN
           MOVE R-CONFIG(1:R-CONFIGLEN) TO R-JB(1:R-CONFIGLEN)
           MOVE R-CONFIGLEN TO R-JBLEN
           MOVE "roles" TO R-JS
           MOVE 5 TO R-JSLEN
           PERFORM R-JOIN-PATH
           MOVE R-JOIN(1:R-JOINLEN) TO R-FR-FOLDER(1:R-JOINLEN)
           MOVE R-JOINLEN TO R-FR-FOLDERLEN
           PERFORM R-FILES-READ
           IF R-FAIL = 1
              MOVE R-ERR TO R-SAVED-ERR
              MOVE SPACES TO R-ERR
              PERFORM R-WRAP-FIND-ERR
           END-IF
           IF R-FAIL = 0 AND R-FR-FOUND = 1
              MOVE "user" TO R-FROM
              MOVE 1 TO R-FOUND-ANY
           END-IF
           IF R-FAIL = 0 AND R-FOUND-ANY = 0
              IF NOT ((R-NAMELEN = 4 AND R-NAME(1:4) = "look") OR
                 (R-NAMELEN = 4 AND R-NAME(1:4) = "talk"))
                 PERFORM R-PROJECT-ROLES
                 IF R-PROJ-FOUND = 1
                    MOVE R-PROJ-ROLES(1:R-PROJ-ROLEN)
                      TO R-FR-FOLDER(1:R-PROJ-ROLEN)
                    MOVE R-PROJ-ROLEN TO R-FR-FOLDERLEN
                    MOVE 1 TO R-FR-KIND
                    MOVE R-NAME(1:R-NAMELEN) TO R-FR-NAME(1:R-NAMELEN)
                    MOVE R-NAMELEN TO R-FR-NAMELEN
                    MOVE 0 TO R-OWN-RAW-PRESENT
                    MOVE 0 TO R-OWN-MD-PRESENT
                    MOVE 0 TO R-FILES-COUNT
                    PERFORM R-FILES-READ
                    IF R-FAIL = 1
                       MOVE R-ERR TO R-SAVED-ERR
                       MOVE SPACES TO R-ERR
                       PERFORM R-WRAP-FIND-ERR
                    END-IF
                    IF R-FAIL = 0 AND R-FR-FOUND = 1
                       MOVE "project" TO R-FROM
                       MOVE 1 TO R-FOUND-ANY
                    END-IF
                 END-IF
              END-IF
           END-IF
           IF R-FAIL = 0 AND R-FOUND-ANY = 0
              PERFORM R-CHECK-BUILTIN-AVAILABLE
              IF R-ISBUILTIN = 1 AND R-LOOK-JSON-EXISTS = 1
                 MOVE "skein" TO R-FROM
                 MOVE 0 TO R-FILES-COUNT
                 MOVE 0 TO R-OWN-RAW-PRESENT
                 MOVE 1 TO R-OWN-MD-PRESENT
                 MOVE 0 TO R-OWN-MDLEN
                 CALL "sp_role_prompt" USING R-NAME R-NAMELEN
                   R-OWN-MD R-CAP-JSON R-OWN-MDLEN RETURNING R-RC
                 IF R-NAMELEN = 7 AND R-NAME(1:7) = "explore"
                    MOVE 1 TO R-OWN-RAW-PRESENT
                    MOVE SPACES TO R-OWN-RAW
           STRING
           R-BASE-JSON-EXPLORE(1:64) DELIMITED BY SIZE
           R-BASE-JSON-EXPLORE2(1:64) DELIMITED BY SIZE
           R-BASE-JSON-EXPLORE3(1:64) DELIMITED BY SIZE
           INTO R-OWN-RAW
           END-STRING
                    PERFORM R-TRIM-OWN-RAW-LEN
                 END-IF
                 IF R-NAMELEN = 4 AND R-NAME(1:4) = "talk"
                    MOVE 1 TO R-OWN-RAW-PRESENT
                    MOVE SPACES TO R-OWN-RAW
                    MOVE R-BASE-JSON-TALK TO R-OWN-RAW
                    PERFORM R-TRIM-OWN-RAW-LEN
                 END-IF
              ELSE
                 MOVE 1 TO R-FAIL
                 MOVE SPACES TO R-ERR
                 MOVE R-CONFIG(1:R-CONFIGLEN) TO R-JB(1:R-CONFIGLEN)
                 MOVE R-CONFIGLEN TO R-JBLEN
                 MOVE "roles" TO R-JS
                 MOVE 5 TO R-JSLEN
                 PERFORM R-JOIN-PATH
                 MOVE R-JOIN(1:R-JOINLEN) TO R-TMP-PATH(1:R-JOINLEN)
                 MOVE R-JOINLEN TO R-TMP-PATHLEN
                 MOVE R-NAME(1:R-NAMELEN)
                   TO R-JS(1:R-NAMELEN)
                 MOVE R-NAMELEN TO R-JSLEN
                 MOVE ".json" TO R-JS(R-JSLEN + 1:5)
                 ADD 5 TO R-JSLEN
                 MOVE R-TMP-PATH(1:R-TMP-PATHLEN)
                   TO R-JB(1:R-TMP-PATHLEN)
                 MOVE R-TMP-PATHLEN TO R-JBLEN
                 PERFORM R-JOIN-PATH
                 MOVE R-JOIN(1:R-JOINLEN) TO R-PATH(1:R-JOINLEN)
                 MOVE R-JOINLEN TO R-PATHLEN
                 PERFORM R-SHORT-PATH
           STRING
           "there is no role """ DELIMITED BY SIZE
           R-NAME(1:R-NAMELEN) DELIMITED BY SIZE
           """: no file " DELIMITED BY SIZE
           R-SHORT(1:R-SHORTLEN) DELIMITED BY SIZE
           INTO R-ERR
           END-STRING
              END-IF
           END-IF.

       R-TRIM-OWN-RAW-LEN.
           MOVE 0 TO R-OWN-RAWLEN
           PERFORM VARYING R-I FROM R-CAP-JSON BY -1 UNTIL R-I < 1 OR
              R-OWN-RAW(R-I:1) NOT = SPACE
              CONTINUE
           END-PERFORM
           MOVE R-I TO R-OWN-RAWLEN.

       R-WRAP-FIND-ERR.
           MOVE SPACES TO R-ERR
           STRING
           "role """ DELIMITED BY SIZE
           R-NAME(1:R-NAMELEN) DELIMITED BY SIZE
           """: " DELIMITED BY SIZE
           R-SAVED-ERR(1:512) DELIMITED BY SIZE
           INTO R-ERR
           END-STRING.

       R-WRAP-BAD.
           MOVE SPACES TO R-BADTEXT
           MOVE 1 TO R-W
           STRING
           "role """ DELIMITED BY SIZE
           R-NAME(1:R-NAMELEN) DELIMITED BY SIZE
           """: " DELIMITED BY SIZE
           INTO R-BADTEXT
           WITH POINTER R-W
           END-STRING
           IF R-SAVED-COUNT > 0
              MOVE R-SF-PATH(1) TO R-PATH(1:R-SF-LEN(1))
              MOVE R-SF-LEN(1) TO R-PATHLEN
              PERFORM R-SHORT-PATH
              STRING
              R-SHORT(1:R-SHORTLEN) DELIMITED BY SIZE
              ": " DELIMITED BY SIZE
              INTO R-BADTEXT
              WITH POINTER R-W
              END-STRING
           END-IF
           MOVE 0 TO R-N
           PERFORM VARYING R-J FROM 512 BY -1 UNTIL R-J < 1 OR
              R-MSG(R-J:1) NOT = SPACE
              CONTINUE
           END-PERFORM
           MOVE R-J TO R-N
           IF R-N > 0
              STRING
              R-MSG(1:R-N) DELIMITED BY SIZE
              INTO R-BADTEXT
              WITH POINTER R-W
              END-STRING
           END-IF
           MOVE R-BADTEXT TO R-ERR
           MOVE 1 TO R-FAIL.

       R-FILES-READ.
           MOVE 0 TO R-FR-FOUND R-OWN-RAW-PRESENT R-OWN-MD-PRESENT
           MOVE 0 TO R-FILES-COUNT
           MOVE SPACES TO R-OWN-RAW R-OWN-MD
           MOVE 0 TO R-FAIL
           MOVE R-FR-FOLDER(1:R-FR-FOLDERLEN)
             TO R-JB(1:R-FR-FOLDERLEN)
           MOVE R-FR-FOLDERLEN TO R-JBLEN
           MOVE R-FR-NAME(1:R-FR-NAMELEN) TO R-JS(1:R-FR-NAMELEN)
           MOVE R-FR-NAMELEN TO R-JSLEN
           MOVE ".json" TO R-JS(R-JSLEN + 1:5)
           ADD 5 TO R-JSLEN
           PERFORM R-JOIN-PATH
           MOVE R-JOIN(1:R-JOINLEN) TO R-PATH(1:R-JOINLEN)
           MOVE R-JOINLEN TO R-PATHLEN
           CALL "sp_read_role_text" USING R-PATH R-PATHLEN R-OWN-RAW
             R-CAP-JSON R-READ-LEN R-READ-STATUS R-READ-ERRNO
             R-FR-KIND RETURNING R-RC
           PERFORM R-HANDLE-READ-JSON
           IF R-FAIL = 0
              MOVE R-FR-FOLDER(1:R-FR-FOLDERLEN)
                TO R-JB(1:R-FR-FOLDERLEN)
              MOVE R-FR-FOLDERLEN TO R-JBLEN
              MOVE R-FR-NAME(1:R-FR-NAMELEN)
                TO R-JS(1:R-FR-NAMELEN)
              MOVE R-FR-NAMELEN TO R-JSLEN
              MOVE ".md" TO R-JS(R-JSLEN + 1:3)
              ADD 3 TO R-JSLEN
              PERFORM R-JOIN-PATH
              MOVE R-JOIN(1:R-JOINLEN) TO R-PATH(1:R-JOINLEN)
              MOVE R-JOINLEN TO R-PATHLEN
              CALL "sp_read_role_text" USING R-PATH R-PATHLEN R-OWN-MD
                R-CAP-JSON R-READ-LEN R-READ-STATUS R-READ-ERRNO
                R-FR-KIND RETURNING R-RC
              PERFORM R-HANDLE-READ-MD
           END-IF.

       R-HANDLE-READ-JSON.
           EVALUATE R-READ-STATUS
              WHEN 0
                 MOVE 1 TO R-OWN-RAW-PRESENT R-FR-FOUND
                 MOVE R-READ-LEN TO R-OWN-RAWLEN
                 PERFORM R-ADD-FILE
              WHEN 1
                 CONTINUE
              WHEN 2
                 PERFORM R-READ-SYMLINK-ERR
              WHEN 3
                 PERFORM R-READ-NOTREG-ERR
              WHEN 4
                 PERFORM R-READ-NOTREG-ERR
              WHEN OTHER
                 PERFORM R-READ-IO-ERR
           END-EVALUATE.

       R-HANDLE-READ-MD.
           EVALUATE R-READ-STATUS
              WHEN 0
                 MOVE 1 TO R-OWN-MD-PRESENT R-FR-FOUND
                 MOVE R-READ-LEN TO R-OWN-MDLEN
                 PERFORM R-ADD-FILE
              WHEN 1
                 CONTINUE
              WHEN 2
                 PERFORM R-READ-SYMLINK-ERR
              WHEN 3
                 PERFORM R-READ-NOTREG-ERR
              WHEN 4
                 PERFORM R-READ-NOTREG-ERR
              WHEN OTHER
                 PERFORM R-READ-IO-ERR
           END-EVALUATE.

       R-ADD-FILE.
           IF R-FILES-COUNT >= 8
              MOVE 1 TO R-FAIL
              MOVE SPACES TO R-ERR
           STRING
           "resource_limit: too many role files" DELIMITED BY SIZE
           INTO R-ERR
           END-STRING
           ELSE
              ADD 1 TO R-FILES-COUNT
              MOVE R-PATH(1:R-PATHLEN)
                TO R-FL-PATH(R-FILES-COUNT)(1:R-PATHLEN)
              MOVE R-PATHLEN TO R-FL-LEN(R-FILES-COUNT)
           END-IF.

       R-READ-SYMLINK-ERR.
           MOVE 1 TO R-FAIL
           PERFORM R-SHORT-PATH
           MOVE SPACES TO R-ERR
           STRING
           R-SHORT(1:R-SHORTLEN) DELIMITED BY SIZE
           ": it is a symbolic link" DELIMITED BY SIZE
           ", which is not allowed for project rol" DELIMITED BY SIZE
           "es" DELIMITED BY SIZE
           INTO R-ERR
           END-STRING.

       R-READ-NOTREG-ERR.
           MOVE 1 TO R-FAIL
           PERFORM R-SHORT-PATH
           MOVE SPACES TO R-ERR
           STRING
           R-SHORT(1:R-SHORTLEN) DELIMITED BY SIZE
           ": it is not a regular" DELIMITED BY SIZE
           " file of at most 64 kB" DELIMITED BY SIZE
           INTO R-ERR
           END-STRING.

       R-READ-IO-ERR.
           MOVE 1 TO R-FAIL
           PERFORM R-SHORT-PATH
           PERFORM R-BUILD-IO-TEXT
           MOVE SPACES TO R-ERR
           STRING
           R-SHORT(1:R-SHORTLEN) DELIMITED BY SIZE
           ": " DELIMITED BY SIZE
           R-IO-TEXT(1:R-IO-TEXTLEN) DELIMITED BY SIZE
           INTO R-ERR
           END-STRING.

       R-BUILD-IO-TEXT.
           MOVE SPACES TO R-IO-TEXT
           EVALUATE R-READ-ERRNO
              WHEN 2
                 MOVE "No such file or directory (os error 2)"
                   TO R-IO-TEXT
                 MOVE 37 TO R-IO-TEXTLEN
              WHEN 13
                 MOVE "Permission denied (os error 13)"
                   TO R-IO-TEXT
                 MOVE 32 TO R-IO-TEXTLEN
              WHEN OTHER
                 MOVE R-READ-ERRNO TO R-VAL
                 PERFORM R-FMT-INT
           STRING
           "I/O error (os error " DELIMITED BY SIZE
           R-STR(1:R-STRLEN) DELIMITED BY SIZE
           ")" DELIMITED BY SIZE
           INTO R-IO-TEXT
           END-STRING
                 MOVE 0 TO R-IO-TEXTLEN
                 PERFORM VARYING R-J FROM 128 BY -1 UNTIL R-J < 1 OR
                    R-IO-TEXT(R-J:1) NOT = SPACE
                    CONTINUE
                 END-PERFORM
                 MOVE R-J TO R-IO-TEXTLEN
           END-EVALUATE.

       R-SHORT-PATH.
           MOVE SPACES TO R-SHORT
           MOVE R-PATH(1:R-PATHLEN) TO R-SHORT(1:R-PATHLEN)
           MOVE R-PATHLEN TO R-SHORTLEN
           MOVE SPACES TO R-HOME-ENV
           ACCEPT R-HOME-ENV FROM ENVIRONMENT "HOME"
           MOVE 0 TO R-HOME-ENVLEN
           PERFORM VARYING R-I FROM 4096 BY -1 UNTIL R-I < 1 OR
              R-HOME-ENV(R-I:1) NOT = SPACE
              CONTINUE
           END-PERFORM
           MOVE R-I TO R-HOME-ENVLEN
           IF R-HOME-ENVLEN > 0
              IF R-PATHLEN >= R-HOME-ENVLEN
                 IF R-PATH(1:R-HOME-ENVLEN) =
                    R-HOME-ENV(1:R-HOME-ENVLEN)
                    IF R-PATHLEN = R-HOME-ENVLEN
                       MOVE "~/" TO R-SHORT
                       MOVE 2 TO R-SHORTLEN
                    ELSE
                       IF R-PATH(R-HOME-ENVLEN + 1:1) = "/"
                          MOVE SPACES TO R-SHORT
                          MOVE "~/" TO R-SHORT
                          MOVE 2 TO R-SHORTLEN
                          IF R-PATHLEN > R-HOME-ENVLEN + 1
                             MOVE R-PATH(R-HOME-ENVLEN + 2:
                               R-PATHLEN - R-HOME-ENVLEN - 1)
                               TO R-SHORT(3:R-PATHLEN -
                               R-HOME-ENVLEN - 1)
                             COMPUTE R-SHORTLEN =
                               R-PATHLEN - R-HOME-ENVLEN + 1
                          END-IF
                       END-IF
                    END-IF
                 END-IF
              END-IF
           END-IF.

       R-CHECK-BUILTIN-AVAILABLE.
           MOVE 0 TO R-ISBUILTIN
           EVALUATE TRUE
              WHEN R-NAMELEN = 5 AND R-NAME(1:5) = "audit"
                 MOVE 1 TO R-ISBUILTIN
              WHEN R-NAMELEN = 5 AND R-NAME(1:5) = "debug"
                 MOVE 1 TO R-ISBUILTIN
              WHEN R-NAMELEN = 7 AND R-NAME(1:7) = "explore"
                 MOVE 1 TO R-ISBUILTIN
              WHEN R-NAMELEN = 4 AND R-NAME(1:4) = "plan"
                 MOVE 1 TO R-ISBUILTIN
              WHEN R-NAMELEN = 8 AND R-NAME(1:8) = "research"
                 MOVE 1 TO R-ISBUILTIN
              WHEN R-NAMELEN = 6 AND R-NAME(1:6) = "review"
                 MOVE 1 TO R-ISBUILTIN
              WHEN R-NAMELEN = 4 AND R-NAME(1:4) = "talk"
                 MOVE 1 TO R-ISBUILTIN
              WHEN R-NAMELEN = 4 AND R-NAME(1:4) = "test"
                 MOVE 1 TO R-ISBUILTIN
           END-EVALUATE
           MOVE 0 TO R-LOOK-JSON-EXISTS
           MOVE R-CONFIG(1:R-CONFIGLEN) TO R-JB(1:R-CONFIGLEN)
           MOVE R-CONFIGLEN TO R-JBLEN
           MOVE "roles/look.json" TO R-JS
           MOVE 15 TO R-JSLEN
           PERFORM R-JOIN-PATH
           MOVE R-JOIN(1:R-JOINLEN) TO R-PATH(1:R-JOINLEN)
           MOVE R-JOINLEN TO R-PATHLEN
           CALL "sp_file_exists" USING R-PATH R-PATHLEN R-EXISTS
             RETURNING R-RC
           IF R-EXISTS = 1
              MOVE 1 TO R-LOOK-JSON-EXISTS
           END-IF.

       R-JOIN-PATH.
           MOVE SPACES TO R-JOIN
           IF R-JBLEN = 0
              MOVE R-JS(1:R-JSLEN) TO R-JOIN(1:R-JSLEN)
              MOVE R-JSLEN TO R-JOINLEN
           ELSE
              IF R-JB(R-JBLEN:1) = "/"
                 MOVE R-JB(1:R-JBLEN) TO R-JOIN(1:R-JBLEN)
                 IF R-JSLEN > 0
                    MOVE R-JS(1:R-JSLEN)
                      TO R-JOIN(R-JBLEN + 1:R-JSLEN)
                 END-IF
                 COMPUTE R-JOINLEN = R-JBLEN + R-JSLEN
              ELSE
                 MOVE R-JB(1:R-JBLEN) TO R-JOIN(1:R-JBLEN)
                 MOVE "/" TO R-JOIN(R-JBLEN + 1:1)
                 IF R-JSLEN > 0
                    MOVE R-JS(1:R-JSLEN)
                      TO R-JOIN(R-JBLEN + 2:R-JSLEN)
                 END-IF
                 COMPUTE R-JOINLEN = R-JBLEN + 1 + R-JSLEN
              END-IF
           END-IF.

       R-PARENT-PATH.
           MOVE SPACES TO R-PATH3
           IF R-PATHLEN <= 1
              MOVE R-PATH(1:R-PATHLEN) TO R-PATH3(1:R-PATHLEN)
              MOVE R-PATHLEN TO R-PATH3LEN
           ELSE
              MOVE 0 TO R-I
              PERFORM VARYING R-J FROM R-PATHLEN BY -1 UNTIL R-J < 1 OR
                 R-I > 0
                 IF R-PATH(R-J:1) = "/"
                    MOVE R-J TO R-I
                 END-IF
              END-PERFORM
              IF R-I <= 1
                 MOVE "/" TO R-PATH3
                 MOVE 1 TO R-PATH3LEN
              ELSE
                 COMPUTE R-PATH3LEN = R-I - 1
                 MOVE R-PATH(1:R-PATH3LEN)
                   TO R-PATH3(1:R-PATH3LEN)
              END-IF
           END-IF.

       R-PROJECT-ROLES.
           MOVE 0 TO R-PROJ-FOUND R-GIT-FOUND R-ANC-COUNT
           MOVE SPACES TO R-PROJ-ROLES
           CALL "sp_realpath" USING R-HERE R-HERELEN R-REAL 4096
             R-REALLEN RETURNING R-RC
           IF R-RC = 0
              MOVE R-REAL(1:R-REALLEN) TO R-PATH(1:R-REALLEN)
              MOVE R-REALLEN TO R-PATHLEN
              MOVE 1 TO R-LOOP
              PERFORM UNTIL R-LOOP = 0
                 IF R-ANC-COUNT < 128
                    ADD 1 TO R-ANC-COUNT
                    MOVE R-PATH(1:R-PATHLEN)
                      TO R-ANC-PATH(R-ANC-COUNT)(1:R-PATHLEN)
                    MOVE R-PATHLEN TO R-ANC-LEN(R-ANC-COUNT)
                 END-IF
                 MOVE R-PATH(1:R-PATHLEN) TO R-JB(1:R-PATHLEN)
                 MOVE R-PATHLEN TO R-JBLEN
                 MOVE ".git" TO R-JS
                 MOVE 4 TO R-JSLEN
                 PERFORM R-JOIN-PATH
                 MOVE R-JOIN(1:R-JOINLEN) TO R-PATH2(1:R-JOINLEN)
                 MOVE R-JOINLEN TO R-PATH2LEN
                 CALL "sp_file_exists" USING R-PATH2 R-PATH2LEN
                   R-EXISTS RETURNING R-RC
                 IF R-EXISTS = 1
                    MOVE 1 TO R-GIT-FOUND
                    MOVE 0 TO R-LOOP
                 ELSE
                    IF R-PATHLEN = 1 AND R-PATH(1:1) = "/"
                       MOVE 0 TO R-LOOP
                    ELSE
                       PERFORM R-PARENT-PATH
                       MOVE R-PATH3(1:R-PATH3LEN)
                         TO R-PATH(1:R-PATH3LEN)
                       MOVE R-PATH3LEN TO R-PATHLEN
                    END-IF
                 END-IF
              END-PERFORM
              IF R-GIT-FOUND = 1
                 MOVE R-ANC-COUNT TO R-N
              ELSE
                 MOVE 1 TO R-N
              END-IF
              PERFORM VARYING R-I FROM 1 BY 1 UNTIL R-I > R-N OR
                 R-PROJ-FOUND = 1
                 MOVE R-ANC-PATH(R-I)(1:R-ANC-LEN(R-I))
                   TO R-PATH(1:R-ANC-LEN(R-I))
                 MOVE R-ANC-LEN(R-I) TO R-PATHLEN
                 MOVE R-PATH(1:R-PATHLEN) TO R-JB(1:R-PATHLEN)
                 MOVE R-PATHLEN TO R-JBLEN
                 MOVE ".skein/roles" TO R-JS
                 MOVE 12 TO R-JSLEN
                 PERFORM R-JOIN-PATH
                 MOVE R-JOIN(1:R-JOINLEN) TO R-PATH2(1:R-JOINLEN)
                 MOVE R-JOINLEN TO R-PATH2LEN
                 CALL "sp_is_dir" USING R-PATH2 R-PATH2LEN R-ISDIR
                 IF R-ISDIR = 1
                    MOVE 1 TO R-PROJ-FOUND
                    MOVE R-PATH2(1:R-PATH2LEN)
                      TO R-PROJ-ROLES(1:R-PATH2LEN)
                    MOVE R-PATH2LEN TO R-PROJ-ROLEN
                 END-IF
              END-PERFORM
           END-IF.

       R-BUILD-ROLE.
           MOVE 0 TO R-FAIL
           MOVE SPACES TO R-ERR
           MOVE R-FILES-COUNT TO R-SAVED-COUNT
           PERFORM VARYING R-I FROM 1 BY 1 UNTIL R-I > R-FILES-COUNT
              MOVE R-FL-PATH(R-I) TO R-SF-PATH(R-I)
              MOVE R-FL-LEN(R-I) TO R-SF-LEN(R-I)
           END-PERFORM
           MOVE R-OWN-RAW-PRESENT TO R-FIND-SET-PRESENT
           MOVE R-OWN-RAW-PRESENT TO R-EFF-SET-PRESENT
           IF R-EFF-SET-PRESENT = 0 AND R-FROM NOT = "project"
              IF (R-NAMELEN = 7 AND R-NAME(1:7) = "explore") OR
                 (R-NAMELEN = 4 AND R-NAME(1:4) = "talk")
                 MOVE 1 TO R-EFF-SET-PRESENT
                 MOVE 1 TO R-OWN-RAW-PRESENT
                 MOVE SPACES TO R-OWN-RAW
                 IF R-NAMELEN = 7
           STRING
           R-BASE-JSON-EXPLORE(1:64) DELIMITED BY SIZE
           R-BASE-JSON-EXPLORE2(1:64) DELIMITED BY SIZE
           R-BASE-JSON-EXPLORE3(1:64) DELIMITED BY SIZE
           INTO R-OWN-RAW
           END-STRING
                 ELSE
                    MOVE R-BASE-JSON-TALK TO R-OWN-RAW
                 END-IF
                 PERFORM R-TRIM-OWN-RAW-LEN
              END-IF
           END-IF
           IF R-OWN-RAW-PRESENT = 1
              MOVE R-OWN-RAW(1:R-OWN-RAWLEN) TO R-SRC(1:R-OWN-RAWLEN)
              MOVE R-OWN-RAWLEN TO R-SRCLEN
              PERFORM R-PARSE-ROLE-JSON
              IF R-PARSE-FAIL = 1
                 MOVE 1 TO R-FAIL
                 MOVE R-PARSE-ERR TO R-MSG
                 PERFORM R-WRAP-BAD
                 MOVE SPACES TO R-ERR2
           STRING
           "invalid_settings_file: " DELIMITED BY SIZE
           R-ERR DELIMITED BY SIZE
           INTO R-ERR2
           END-STRING
                 MOVE R-ERR2 TO R-ERR
              END-IF
           ELSE
              PERFORM R-RESET-RF
           END-IF
           IF R-FAIL = 0
              PERFORM R-BUILD-PROMPT-PART
           END-IF
           IF R-FAIL = 0
              PERFORM R-CHECK-FORBIDDEN
           END-IF
           IF R-FAIL = 0
              PERFORM R-RESOLVE-LIKE
           END-IF
           IF R-FAIL = 0
              MOVE 0 TO R-OWN-ROUTES-SOME R-OWN-SUB-NONE
                R-OWN-PREF-NONE
              IF RF-ROUTES-STATE = 2
                 MOVE 1 TO R-OWN-ROUTES-SOME
              END-IF
              IF RF-SUBAGENTS-STATE NOT = 2
                 MOVE 1 TO R-OWN-SUB-NONE
              END-IF
              IF RF-PREF-STATE NOT = 2
                 MOVE 1 TO R-OWN-PREF-NONE
              END-IF
              IF R-LIKE-TO-USE-PRESENT = 0
                 PERFORM R-BUILD-STANDALONE
              ELSE
                 PERFORM R-BUILD-INHERITED
              END-IF
           END-IF.

       R-BUILD-PROMPT-PART.
           MOVE 0 TO R-WORDS-PRESENT R-TITLE-PRESENT
             R-MD-BODY-PRESENT
           IF R-OWN-MD-PRESENT = 1
              MOVE 1 TO R-WORDS-PRESENT
              MOVE R-OWN-MDLEN TO R-WORDS-LEN
              MOVE R-OWN-MD(1:R-OWN-MDLEN) TO R-WORDS(1:R-OWN-MDLEN)
           ELSE
              IF R-FROM = "user" AND R-FIND-SET-PRESENT = 1
                 PERFORM R-DEFAULT-PROMPT-OWN
              END-IF
           END-IF
           IF R-WORDS-PRESENT = 1
              MOVE R-WORDS(1:R-WORDS-LEN) TO R-TIN(1:R-WORDS-LEN)
              MOVE R-WORDS-LEN TO R-TINLEN
              PERFORM R-PROMPT-HEADING
              MOVE R-BODY(1:R-BODY-LEN) TO R-TOLD(1:R-BODY-LEN)
              MOVE R-BODY-LEN TO R-TOLD-LEN
              IF R-BODY-LEN > 0
                 MOVE 1 TO R-MD-BODY-PRESENT R-TOLD-PRESENT
              END-IF
           END-IF
           IF R-MD-BODY-PRESENT = 1 AND RF-SYS-STATE = 2
              MOVE 1 TO R-FAIL
              MOVE SPACES TO R-MSG
           STRING
           "the prompt is defined both here and in" DELIMITED BY SIZE
           " " DELIMITED BY SIZE
           R-NAME(1:R-NAMELEN) DELIMITED BY SIZE
           ".md; remove one of them" DELIMITED BY SIZE
           INTO R-MSG
           END-STRING
              PERFORM R-WRAP-BAD
           END-IF
           IF R-FAIL = 0
              IF R-MD-BODY-PRESENT = 0 AND RF-SYS-STATE = 2
                 MOVE 1 TO R-TOLD-PRESENT
                 MOVE RF-SYS-LEN TO R-TOLD-LEN
                 MOVE RF-SYS(1:RF-SYS-LEN) TO R-TOLD(1:RF-SYS-LEN)
              END-IF
              IF R-MD-BODY-PRESENT = 0 AND RF-SYS-STATE NOT = 2
                 MOVE 0 TO R-TOLD-PRESENT R-TOLD-LEN
              END-IF
              MOVE 0 TO R-ABOUT-PRESENT
              IF RF-ABOUT-STATE = 2
                 MOVE 1 TO R-ABOUT-PRESENT
                 MOVE RF-ABOUT-LEN TO R-ABOUT-LEN
                 MOVE RF-ABOUT(1:RF-ABOUT-LEN)
                   TO R-ABOUT(1:RF-ABOUT-LEN)
              ELSE
                 IF R-TITLE-PRESENT = 1
                    MOVE 1 TO R-ABOUT-PRESENT
                    MOVE R-TITLE-LEN TO R-ABOUT-LEN
                    MOVE R-TITLE(1:R-TITLE-LEN)
                      TO R-ABOUT(1:R-TITLE-LEN)
                 END-IF
              END-IF
              MOVE 0 TO R-OWNPROMPT-PRESENT
              IF R-TOLD-PRESENT = 1 AND R-TOLD-LEN > 0
                 MOVE 1 TO R-OWNPROMPT-PRESENT
                 MOVE R-TOLD-LEN TO R-OWNPROMPT-LEN
                 MOVE R-TOLD(1:R-TOLD-LEN)
                   TO R-OWNPROMPT(1:R-TOLD-LEN)
              END-IF
           END-IF.

       R-DEFAULT-PROMPT-OWN.
           MOVE 0 TO R-WORDS-PRESENT
           IF R-NAMELEN = 5 AND R-NAME(1:5) = "audit"
              PERFORM R-DEFAULT-PROMPT-GET
           ELSE
              IF R-NAMELEN = 5 AND R-NAME(1:5) = "debug"
                 PERFORM R-DEFAULT-PROMPT-GET
              ELSE
                 IF R-NAMELEN = 7 AND R-NAME(1:7) = "explore"
                    PERFORM R-DEFAULT-PROMPT-GET
                 ELSE
                    IF R-NAMELEN = 4 AND R-NAME(1:4) = "plan"
                       PERFORM R-DEFAULT-PROMPT-GET
                    ELSE
                       IF R-NAMELEN = 8 AND
                          R-NAME(1:8) = "research"
                          PERFORM R-DEFAULT-PROMPT-GET
                       ELSE
                          IF R-NAMELEN = 6 AND
                             R-NAME(1:6) = "review"
                             PERFORM R-DEFAULT-PROMPT-GET
                          ELSE
                             IF R-NAMELEN = 4 AND
                                R-NAME(1:4) = "talk"
                                IF RF-VIEW-STATE = 1
                                   PERFORM R-DEFAULT-PROMPT-GET
                                END-IF
                             ELSE
                                IF R-NAMELEN = 4 AND
                                   R-NAME(1:4) = "test"
                                   PERFORM R-DEFAULT-PROMPT-GET
                                END-IF
                             END-IF
                          END-IF
                       END-IF
                    END-IF
                 END-IF
              END-IF
           END-IF.

       R-DEFAULT-PROMPT-GET.
           IF RF-SYS-STATE = 0
              CALL "sp_role_prompt" USING R-NAME R-NAMELEN
                R-WORDS R-CAP-JSON R-WORDS-LEN RETURNING R-RC
              IF R-RC = 0
                 MOVE 1 TO R-WORDS-PRESENT
              END-IF
           END-IF.

       R-PROMPT-HEADING.
           MOVE 0 TO R-TITLE-PRESENT R-BODY-LEN
           MOVE SPACES TO R-TITLE R-BODY
           PERFORM R-TRIM-TIN
           MOVE R-TOUT(1:R-TOUTLEN) TO R-TIN(1:R-TOUTLEN)
           MOVE R-TOUTLEN TO R-TINLEN
           IF R-TINLEN >= 2 AND R-TIN(1:2) = "# "
              MOVE 1 TO R-TITLE-PRESENT
              MOVE R-TIN(1:R-TINLEN) TO R-TIN2(1:R-TINLEN)
              MOVE R-TINLEN TO R-TIN2LEN
              MOVE 0 TO R-NL
              PERFORM VARYING R-J FROM 3 BY 1 UNTIL R-J > R-TIN2LEN OR
                 R-NL > 0
                 IF R-TIN2(R-J:1) = X"0A"
                    MOVE R-J TO R-NL
                 END-IF
              END-PERFORM
              IF R-NL > 0
                 COMPUTE R-N = R-NL - 3
                 MOVE 0 TO R-TINLEN
                 IF R-N > 0
                    MOVE R-TIN2(3:R-N) TO R-TIN(1:R-N)
                    MOVE R-N TO R-TINLEN
                 END-IF
                 PERFORM R-TRIM-TIN
                 MOVE R-TOUT(1:R-TOUTLEN) TO R-TITLE(1:R-TOUTLEN)
                 MOVE R-TOUTLEN TO R-TITLE-LEN
                 COMPUTE R-N = R-TIN2LEN - R-NL
                 MOVE 0 TO R-TINLEN
                 IF R-N > 0
                    MOVE R-TIN2(R-NL + 1:R-N) TO R-TIN(1:R-N)
                    MOVE R-N TO R-TINLEN
                 END-IF
                 PERFORM R-TRIM-TIN
                 MOVE R-TOUT(1:R-TOUTLEN) TO R-BODY(1:R-TOUTLEN)
                 MOVE R-TOUTLEN TO R-BODY-LEN
              ELSE
                 COMPUTE R-N = R-TIN2LEN - 2
                 MOVE 0 TO R-TINLEN
                 IF R-N > 0
                    MOVE R-TIN2(3:R-N) TO R-TIN(1:R-N)
                    MOVE R-N TO R-TINLEN
                 END-IF
                 PERFORM R-TRIM-TIN
                 MOVE R-TOUT(1:R-TOUTLEN) TO R-TITLE(1:R-TOUTLEN)
                 MOVE R-TOUTLEN TO R-TITLE-LEN
                 MOVE 0 TO R-BODY-LEN
              END-IF
           ELSE
              MOVE R-TIN(1:R-TINLEN) TO R-BODY(1:R-TINLEN)
              MOVE R-TINLEN TO R-BODY-LEN
           END-IF.

       R-TRIM-TIN.
           MOVE 0 TO R-TOUTLEN
           MOVE SPACES TO R-TOUT
           MOVE 0 TO R-I
           PERFORM VARYING R-J FROM 1 BY 1 UNTIL R-J > R-TINLEN OR
              R-I > 0
              MOVE R-TIN(R-J:1) TO R-CH
              MOVE FUNCTION ORD(R-CH) TO R-ORD
              SUBTRACT 1 FROM R-ORD
              IF NOT ((R-ORD >= 9 AND R-ORD <= 13) OR R-ORD = 32)
                 MOVE R-J TO R-I
              END-IF
           END-PERFORM
           IF R-I > 0
              MOVE 0 TO R-N
              PERFORM VARYING R-J FROM R-TINLEN BY -1 UNTIL R-J < R-I OR
                 R-N > 0
                 MOVE R-TIN(R-J:1) TO R-CH
                 MOVE FUNCTION ORD(R-CH) TO R-ORD
                 SUBTRACT 1 FROM R-ORD
                 IF NOT ((R-ORD >= 9 AND R-ORD <= 13) OR R-ORD = 32)
                    MOVE R-J TO R-N
                 END-IF
              END-PERFORM
              IF R-N >= R-I
                 COMPUTE R-TOUTLEN = R-N - R-I + 1
                 MOVE R-TIN(R-I:R-TOUTLEN)
                   TO R-TOUT(1:R-TOUTLEN)
              END-IF
           END-IF.

       R-CHECK-FORBIDDEN.
           IF R-FROM NOT = "user"
              MOVE 0 TO R-FOUND-ANY
              IF RF-ROUTES-STATE NOT = 0
                 MOVE 1 TO R-FOUND-ANY
                 MOVE "routes" TO R-KEY
                 MOVE 6 TO R-KEYLEN
              END-IF
              IF R-FOUND-ANY = 0 AND RF-PREF-STATE NOT = 0
                 MOVE 1 TO R-FOUND-ANY
                 MOVE "preferred_model" TO R-KEY
                 MOVE 15 TO R-KEYLEN
              END-IF
              IF R-FOUND-ANY = 0 AND RF-SUBAGENTS-STATE NOT = 0
                 MOVE 1 TO R-FOUND-ANY
                 MOVE "subagents" TO R-KEY
                 MOVE 9 TO R-KEYLEN
              END-IF
              IF R-FOUND-ANY = 0 AND RF-DELEGATE-STATE NOT = 0
                 MOVE 1 TO R-FOUND-ANY
                 MOVE "delegate_roles" TO R-KEY
                 MOVE 14 TO R-KEYLEN
              END-IF
              IF R-FOUND-ANY = 0 AND RF-AUTO-STATE NOT = 0
                 MOVE 1 TO R-FOUND-ANY
                 MOVE "auto_delegate" TO R-KEY
                 MOVE 13 TO R-KEYLEN
              END-IF
              IF R-FOUND-ANY = 0 AND RF-DELEGATION-STATE NOT = 0
                 MOVE 1 TO R-FOUND-ANY
                 MOVE "delegation" TO R-KEY
                 MOVE 10 TO R-KEYLEN
              END-IF
              IF R-FOUND-ANY = 0 AND RF-ALLOW-STATE NOT = 0
                 MOVE 1 TO R-FOUND-ANY
                 MOVE "allow_project_roles" TO R-KEY
                 MOVE 19 TO R-KEYLEN
              END-IF
              IF R-FOUND-ANY = 0 AND RF-WEB-STATE NOT = 0
                 MOVE 1 TO R-FOUND-ANY
                 MOVE "web" TO R-KEY
                 MOVE 3 TO R-KEYLEN
              END-IF
              IF R-FOUND-ANY = 0 AND RF-SEARCH-STATE NOT = 0
                 MOVE 1 TO R-FOUND-ANY
                 MOVE "search" TO R-KEY
                 MOVE 6 TO R-KEYLEN
              END-IF
              IF R-FOUND-ANY = 0 AND RF-CLARIFY-STATE NOT = 0
                 MOVE 1 TO R-FOUND-ANY
                 MOVE "clarify" TO R-KEY
                 MOVE 7 TO R-KEYLEN
              END-IF
              IF R-FOUND-ANY = 0 AND RF-MCP-STATE NOT = 0
                 MOVE 1 TO R-FOUND-ANY
                 MOVE "mcp" TO R-KEY
                 MOVE 3 TO R-KEYLEN
              END-IF
              IF R-FOUND-ANY = 0 AND RF-TOOLS-STATE NOT = 0
                 MOVE 1 TO R-FOUND-ANY
                 MOVE "tools" TO R-KEY
                 MOVE 5 TO R-KEYLEN
              END-IF
              IF R-FOUND-ANY = 0 AND RF-GUIDANCE-STATE NOT = 0
                 MOVE 1 TO R-FOUND-ANY
                 MOVE "tool_guidance" TO R-KEY
                 MOVE 13 TO R-KEYLEN
              END-IF
              IF R-FOUND-ANY = 0 AND RF-VIEW-STATE = 2
                 MOVE 1 TO R-FOUND-ANY
                 MOVE "view" TO R-KEY
                 MOVE 4 TO R-KEYLEN
              END-IF
              IF R-FOUND-ANY = 0 AND RF-STOP-STATE NOT = 0
                 MOVE 1 TO R-FOUND-ANY
                 MOVE "stop" TO R-KEY
                 MOVE 4 TO R-KEYLEN
              END-IF
              IF R-FOUND-ANY = 1
                 MOVE SPACES TO R-MSG
           STRING
           "a project role can't set """ DELIMITED BY SIZE
           R-KEY(1:R-KEYLEN) DELIMITED BY SIZE
           """: only your own roles determine who " DELIMITED BY SIZE
           "receives the" DELIMITED BY SIZE
           " files, what can be changed and how mu" DELIMITED BY SIZE
           "ch can be spent" DELIMITED BY SIZE
           ". Use ""like"" to inherit from one of " DELIMITED BY SIZE
           "them" DELIMITED BY SIZE
           INTO R-MSG
           END-STRING
                 PERFORM R-WRAP-BAD
              END-IF
           END-IF.

       R-RESOLVE-LIKE.
           MOVE 0 TO R-LIKE-TO-USE-PRESENT
           IF RF-LIKE-STATE = 2
              MOVE 1 TO R-LIKE-TO-USE-PRESENT
              MOVE RF-LIKE-LEN TO R-LIKE-TO-USE-LEN
              MOVE RF-LIKE(1:RF-LIKE-LEN)
                TO R-LIKE-TO-USE(1:RF-LIKE-LEN)
           ELSE
              IF R-EFF-SET-PRESENT = 0
                 MOVE 1 TO R-LIKE-TO-USE-PRESENT
                 MOVE "look" TO R-LIKE-TO-USE
                 MOVE 4 TO R-LIKE-TO-USE-LEN
              ELSE
                 IF RF-ROUTES-STATE = 2
                    MOVE 0 TO R-LIKE-TO-USE-PRESENT
                 ELSE
                    MOVE 1 TO R-FAIL
                    MOVE SPACES TO R-MSG
                    MOVE "specify ""routes"", or ""like"" with the"
                      TO R-MSG
           STRING
           R-MSG(1:36) DELIMITED BY SIZE
           " name of another role" DELIMITED BY SIZE
           INTO R-MSG
           END-STRING
                    PERFORM R-WRAP-BAD
                 END-IF
              END-IF
           END-IF.

       R-BUILD-STANDALONE.
           MOVE RFO TO RBO
           MOVE R-TOLD-PRESENT TO R-SYSFINAL-PRESENT
           MOVE R-TOLD-LEN TO R-SYSFINAL-LEN
           MOVE R-TOLD(1:R-TOLD-LEN)
             TO R-SYSFINAL(1:R-TOLD-LEN)
           MOVE R-FILES-COUNT TO R-FINAL-COUNT
           PERFORM VARYING R-I FROM 1 BY 1 UNTIL R-I > R-FILES-COUNT
              MOVE R-FL-PATH(R-I) TO R-FF-PATH(R-I)
              MOVE R-FL-LEN(R-I) TO R-FF-LEN(R-I)
           END-PERFORM
           MOVE 0 TO R-R-LIKE-PRESENT
           PERFORM R-FILL-RESULT.

       R-BUILD-INHERITED.
           MOVE R-LIKE-TO-USE(1:R-LIKE-TO-USE-LEN)
             TO R-CN-NAME(1:R-LIKE-TO-USE-LEN)
           MOVE R-LIKE-TO-USE-LEN TO R-CN-NAMELEN
           MOVE "role" TO R-CN-WHAT
           MOVE 4 TO R-CN-WHATLEN
           PERFORM R-DO-CHECK-NAME
           IF R-CN-OK = 0
              MOVE 1 TO R-FAIL
              MOVE R-CN-ERR TO R-MSG
              PERFORM R-WRAP-BAD
           END-IF
           IF R-FAIL = 0
              MOVE R-CONFIG(1:R-CONFIGLEN) TO R-JB(1:R-CONFIGLEN)
              MOVE R-CONFIGLEN TO R-JBLEN
              MOVE "roles" TO R-JS
              MOVE 5 TO R-JSLEN
              PERFORM R-JOIN-PATH
              MOVE R-JOIN(1:R-JOINLEN)
                TO R-FR-FOLDER(1:R-JOINLEN)
              MOVE R-JOINLEN TO R-FR-FOLDERLEN
              MOVE R-LIKE-TO-USE(1:R-LIKE-TO-USE-LEN)
                TO R-FR-NAME(1:R-LIKE-TO-USE-LEN)
              MOVE R-LIKE-TO-USE-LEN TO R-FR-NAMELEN
              MOVE 0 TO R-FR-KIND
              MOVE 0 TO R-OWN-RAW-PRESENT R-OWN-MD-PRESENT
              MOVE 0 TO R-FILES-COUNT
              PERFORM R-FILES-READ
           END-IF
           IF R-FAIL = 0
              IF R-FR-FOUND = 0 OR R-OWN-RAW-PRESENT = 0
                 MOVE 1 TO R-FAIL
                 MOVE SPACES TO R-MSG
           STRING
           "it inherits from """ DELIMITED BY SIZE
           R-LIKE-TO-USE(1:R-LIKE-TO-USE-LEN) DELIMITED BY SIZE
           """, which is not one of your roles" DELIMITED BY SIZE
           INTO R-MSG
           END-STRING
                 PERFORM R-WRAP-BAD
              END-IF
           END-IF
           IF R-FAIL = 0
              MOVE RFO TO RBO
              MOVE R-OWN-RAW(1:R-OWN-RAWLEN)
                TO R-SRC(1:R-OWN-RAWLEN)
              MOVE R-OWN-RAWLEN TO R-SRCLEN
              PERFORM R-PARSE-ROLE-JSON
              IF R-PARSE-FAIL = 1
                 MOVE 1 TO R-FAIL
                 MOVE SPACES TO R-ERR
           STRING
           "invalid_settings_file: role """ DELIMITED BY SIZE
           R-LIKE-TO-USE(1:R-LIKE-TO-USE-LEN) DELIMITED BY SIZE
           """: " DELIMITED BY SIZE
           R-PARSE-ERR(1:512) DELIMITED BY SIZE
           INTO R-ERR
           END-STRING
              END-IF
           END-IF
           IF R-FAIL = 0
              IF RF-LIKE-STATE = 2 OR RF-ROUTES-STATE NOT = 2
                 MOVE 1 TO R-FAIL
                 MOVE SPACES TO R-MSG
           STRING
           "it inherits from """ DELIMITED BY SIZE
           R-LIKE-TO-USE(1:R-LIKE-TO-USE-LEN) DELIMITED BY SIZE
           """, which itself inherits; name a role" DELIMITED BY SIZE
           " that defines" DELIMITED BY SIZE
           " ""routes""" DELIMITED BY SIZE
           INTO R-MSG
           END-STRING
                 PERFORM R-WRAP-BAD
              END-IF
           END-IF
           IF R-FAIL = 0
              MOVE 0 TO R-WT-PRESENT
              IF R-OWN-MD-PRESENT = 1
                 MOVE 1 TO R-WT-PRESENT
                 MOVE R-OWN-MDLEN TO R-WT-LEN
                 MOVE R-OWN-MD(1:R-OWN-MDLEN)
                   TO R-WT(1:R-OWN-MDLEN)
              ELSE
                 PERFORM R-DEFAULT-PROMPT-BASE
              END-IF
              PERFORM R-MERGE-BASE
              PERFORM R-FILTER-OWN-ROUTES
              IF R-FROM NOT = "user"
                 PERFORM R-CLAMP-LIMITS
              END-IF
              PERFORM R-JOIN-PROMPTS
              MOVE R-SAVED-COUNT TO R-FINAL-COUNT
              PERFORM VARYING R-I FROM 1 BY 1 UNTIL R-I > R-SAVED-COUNT
                 MOVE R-SF-PATH(R-I) TO R-FF-PATH(R-I)
                 MOVE R-SF-LEN(R-I) TO R-FF-LEN(R-I)
              END-PERFORM
              PERFORM VARYING R-I FROM 1 BY 1
                 UNTIL R-I > R-FILES-COUNT
                 IF R-FINAL-COUNT >= 8
                    MOVE 1 TO R-FAIL
                    MOVE SPACES TO R-ERR
           STRING
           "resource_limit: too many role files" DELIMITED BY SIZE
           INTO R-ERR
           END-STRING
                 ELSE
                    ADD 1 TO R-FINAL-COUNT
                    MOVE R-FL-PATH(R-I)
                      TO R-FF-PATH(R-FINAL-COUNT)
                    MOVE R-FL-LEN(R-I)
                      TO R-FF-LEN(R-FINAL-COUNT)
                 END-IF
              END-PERFORM
              IF R-FAIL = 0
                 MOVE 1 TO R-R-LIKE-PRESENT
                 MOVE R-LIKE-TO-USE-LEN TO R-R-LIKE-LEN
                 MOVE R-LIKE-TO-USE(1:R-LIKE-TO-USE-LEN)
                   TO R-R-LIKE(1:R-LIKE-TO-USE-LEN)
                 PERFORM R-FILL-RESULT
              END-IF
           END-IF.

       R-DEFAULT-PROMPT-BASE.
           MOVE 0 TO R-WT-PRESENT
           MOVE 0 TO R-ISBUILTIN
           EVALUATE TRUE
              WHEN R-LIKE-TO-USE-LEN = 5 AND
                 R-LIKE-TO-USE(1:5) = "audit"
                 MOVE 1 TO R-ISBUILTIN
              WHEN R-LIKE-TO-USE-LEN = 5 AND
                 R-LIKE-TO-USE(1:5) = "debug"
                 MOVE 1 TO R-ISBUILTIN
              WHEN R-LIKE-TO-USE-LEN = 7 AND
                 R-LIKE-TO-USE(1:7) = "explore"
                 MOVE 1 TO R-ISBUILTIN
              WHEN R-LIKE-TO-USE-LEN = 4 AND
                 R-LIKE-TO-USE(1:4) = "plan"
                 MOVE 1 TO R-ISBUILTIN
              WHEN R-LIKE-TO-USE-LEN = 8 AND
                 R-LIKE-TO-USE(1:8) = "research"
                 MOVE 1 TO R-ISBUILTIN
              WHEN R-LIKE-TO-USE-LEN = 6 AND
                 R-LIKE-TO-USE(1:6) = "review"
                 MOVE 1 TO R-ISBUILTIN
              WHEN R-LIKE-TO-USE-LEN = 4 AND
                 R-LIKE-TO-USE(1:4) = "talk"
                 MOVE 1 TO R-ISBUILTIN
              WHEN R-LIKE-TO-USE-LEN = 4 AND
                 R-LIKE-TO-USE(1:4) = "test"
                 MOVE 1 TO R-ISBUILTIN
           END-EVALUATE
           IF R-ISBUILTIN = 1 AND RF-SYS-STATE = 0
              IF NOT (R-LIKE-TO-USE-LEN = 4 AND
                 R-LIKE-TO-USE(1:4) = "talk") OR
                 RF-VIEW-STATE = 1
                 CALL "sp_role_prompt" USING R-LIKE-TO-USE
                   R-LIKE-TO-USE-LEN R-WT R-CAP-JSON R-WT-LEN
                   RETURNING R-RC
                 IF R-RC = 0
                    MOVE 1 TO R-WT-PRESENT
                 END-IF
              END-IF
           END-IF.

       R-MERGE-BASE.
           IF RB-LIKE-STATE = 0
              MOVE RF-LIKE-STATE TO RB-LIKE-STATE
              IF RF-LIKE-STATE = 2
                 MOVE RF-LIKE-LEN TO RB-LIKE-LEN
                 MOVE RF-LIKE TO RB-LIKE
              END-IF
           END-IF
           IF RB-ABOUT-STATE = 0
              MOVE RF-ABOUT-STATE TO RB-ABOUT-STATE
              IF RF-ABOUT-STATE = 2
                 MOVE RF-ABOUT-LEN TO RB-ABOUT-LEN
                 MOVE RF-ABOUT TO RB-ABOUT
              END-IF
           END-IF
           IF RB-ROUTES-STATE = 0
              MOVE RF-ROUTES-STATE TO RB-ROUTES-STATE
              IF RF-ROUTES-STATE = 2
                 MOVE RF-ROUTES-COUNT TO RB-ROUTES-COUNT
                 MOVE RF-ROUTES-TABLE TO RB-ROUTES-TABLE
              END-IF
           END-IF
           IF RB-PREF-STATE = 0
              MOVE RF-PREF-STATE TO RB-PREF-STATE
              IF RF-PREF-STATE = 2
                 MOVE RF-PREF-LEN TO RB-PREF-LEN
                 MOVE RF-PREF TO RB-PREF
              END-IF
           END-IF
           IF RB-SUBAGENTS-STATE = 0
              MOVE RF-SUBAGENTS-STATE TO RB-SUBAGENTS-STATE
              IF RF-SUBAGENTS-STATE = 2
                 MOVE RF-SUBAGENTS-COUNT TO RB-SUBAGENTS-COUNT
                 MOVE RF-SUBAGENTS-TABLE TO RB-SUBAGENTS-TABLE
              END-IF
           END-IF
           IF RB-DELEGATE-STATE = 0
              MOVE RF-DELEGATE-STATE TO RB-DELEGATE-STATE
              IF RF-DELEGATE-STATE = 2
                 MOVE RF-DELEGATE-COUNT TO RB-DELEGATE-COUNT
                 MOVE RF-DELEGATE-TABLE TO RB-DELEGATE-TABLE
              END-IF
           END-IF
           IF RB-AUTO-STATE = 0
              MOVE RF-AUTO-STATE TO RB-AUTO-STATE
              MOVE RF-AUTO-VAL TO RB-AUTO-VAL
           END-IF
           IF RB-DELEGATION-STATE = 0
              MOVE RF-DELEGATION-STATE TO RB-DELEGATION-STATE
              IF RF-DELEGATION-STATE = 2
                 MOVE RF-DELEGATION-LEN TO RB-DELEGATION-LEN
                 MOVE RF-DELEGATION TO RB-DELEGATION
              END-IF
           END-IF
           IF RB-ALLOW-STATE = 0
              MOVE RF-ALLOW-STATE TO RB-ALLOW-STATE
              IF RF-ALLOW-STATE = 2
                 MOVE RF-ALLOW-COUNT TO RB-ALLOW-COUNT
                 MOVE RF-ALLOW-TABLE TO RB-ALLOW-TABLE
              END-IF
           END-IF
           IF RB-WEB-STATE = 0
              MOVE RF-WEB-STATE TO RB-WEB-STATE
              MOVE RF-WEB-VAL TO RB-WEB-VAL
           END-IF
           IF RB-SEARCH-STATE = 0
              MOVE RF-SEARCH-STATE TO RB-SEARCH-STATE
              IF RF-SEARCH-STATE = 2
                 MOVE RF-SEARCH-LEN TO RB-SEARCH-LEN
                 MOVE RF-SEARCH TO RB-SEARCH
              END-IF
           END-IF
           IF RB-CLARIFY-STATE = 0
              MOVE RF-CLARIFY-STATE TO RB-CLARIFY-STATE
              MOVE RF-CLARIFY-VAL TO RB-CLARIFY-VAL
           END-IF
           IF RB-MCP-STATE = 0
              MOVE RF-MCP-STATE TO RB-MCP-STATE
              IF RF-MCP-STATE = 2
                 MOVE RF-MCP-COUNT TO RB-MCP-COUNT
                 MOVE RF-MCP-TABLE TO RB-MCP-TABLE
              END-IF
           END-IF
           IF RB-TOOLS-STATE = 0
              MOVE RF-TOOLS-STATE TO RB-TOOLS-STATE
              IF RF-TOOLS-STATE = 2
                 MOVE RF-TOOLS-COUNT TO RB-TOOLS-COUNT
                 MOVE RF-TOOLS-TABLE TO RB-TOOLS-TABLE
              END-IF
           END-IF
           IF RB-GUIDANCE-STATE = 0
              MOVE RF-GUIDANCE-STATE TO RB-GUIDANCE-STATE
              MOVE RF-GUIDANCE-VAL TO RB-GUIDANCE-VAL
           END-IF
           IF RB-SYS-STATE = 0
              MOVE RF-SYS-STATE TO RB-SYS-STATE
              IF RF-SYS-STATE = 2
                 MOVE RF-SYS-LEN TO RB-SYS-LEN
                 MOVE RF-SYS TO RB-SYS
              END-IF
           END-IF
           IF RB-EFFORT-STATE = 0
              MOVE RF-EFFORT-STATE TO RB-EFFORT-STATE
              IF RF-EFFORT-STATE = 2
                 MOVE RF-EFFORT-LEN TO RB-EFFORT-LEN
                 MOVE RF-EFFORT TO RB-EFFORT
              END-IF
           END-IF
           IF RB-VIEW-STATE = 0
              MOVE RF-VIEW-STATE TO RB-VIEW-STATE
              IF RF-VIEW-STATE = 2
                 MOVE RF-VIEW-READ-COUNT TO RB-VIEW-READ-COUNT
                 MOVE RF-VIEW-READ-TABLE TO RB-VIEW-READ-TABLE
                 MOVE RF-VIEW-WRITE-COUNT TO RB-VIEW-WRITE-COUNT
                 MOVE RF-VIEW-WRITE-TABLE TO RB-VIEW-WRITE-TABLE
                 MOVE RF-VIEW-TIMEOUT TO RB-VIEW-TIMEOUT
                 MOVE RF-VIEW-MAXOUT TO RB-VIEW-MAXOUT
              END-IF
           END-IF
           IF RB-LIMITS-STATE = 0
              MOVE RF-LIMITS-STATE TO RB-LIMITS-STATE
              IF RF-LIMITS-STATE = 2
                 MOVE RF-LIM-REQ-P TO RB-LIM-REQ-P
                 MOVE RF-LIM-REQ TO RB-LIM-REQ
                 MOVE RF-LIM-TOOL-P TO RB-LIM-TOOL-P
                 MOVE RF-LIM-TOOL TO RB-LIM-TOOL
                 MOVE RF-LIM-WALL-P TO RB-LIM-WALL-P
                 MOVE RF-LIM-WALL TO RB-LIM-WALL
                 MOVE RF-LIM-SUBREQ-P TO RB-LIM-SUBREQ-P
                 MOVE RF-LIM-SUBREQ TO RB-LIM-SUBREQ
                 MOVE RF-LIM-SEARCH-P TO RB-LIM-SEARCH-P
                 MOVE RF-LIM-SEARCH TO RB-LIM-SEARCH
                 MOVE RF-LIM-CONC-P TO RB-LIM-CONC-P
                 MOVE RF-LIM-CONC TO RB-LIM-CONC
              END-IF
           ELSE
              IF RB-LIMITS-STATE = 2 AND RF-LIMITS-STATE = 2
                 IF RB-LIM-REQ-P = 0 AND RF-LIM-REQ-P = 1
                    MOVE RF-LIM-REQ TO RB-LIM-REQ
                    MOVE 1 TO RB-LIM-REQ-P
                 END-IF
                 IF RB-LIM-TOOL-P = 0 AND RF-LIM-TOOL-P = 1
                    MOVE RF-LIM-TOOL TO RB-LIM-TOOL
                    MOVE 1 TO RB-LIM-TOOL-P
                 END-IF
                 IF RB-LIM-WALL-P = 0 AND RF-LIM-WALL-P = 1
                    MOVE RF-LIM-WALL TO RB-LIM-WALL
                    MOVE 1 TO RB-LIM-WALL-P
                 END-IF
                 IF RB-LIM-SUBREQ-P = 0 AND RF-LIM-SUBREQ-P = 1
                    MOVE RF-LIM-SUBREQ TO RB-LIM-SUBREQ
                    MOVE 1 TO RB-LIM-SUBREQ-P
                 END-IF
                 IF RB-LIM-SEARCH-P = 0 AND RF-LIM-SEARCH-P = 1
                    MOVE RF-LIM-SEARCH TO RB-LIM-SEARCH
                    MOVE 1 TO RB-LIM-SEARCH-P
                 END-IF
                 IF RB-LIM-CONC-P = 0 AND RF-LIM-CONC-P = 1
                    MOVE RF-LIM-CONC TO RB-LIM-CONC
                    MOVE 1 TO RB-LIM-CONC-P
                 END-IF
              END-IF
           END-IF
           IF RB-STOP-STATE = 0
              MOVE RF-STOP-STATE TO RB-STOP-STATE
              IF RF-STOP-STATE = 2
                 MOVE RF-STOP-WARN-P TO RB-STOP-WARN-P
                 MOVE RF-STOP-WARN-LEN TO RB-STOP-WARN-LEN
                 MOVE RF-STOP-WARN TO RB-STOP-WARN
                 MOVE RF-STOP-USD-P TO RB-STOP-USD-P
                 MOVE RF-STOP-USD-LEN TO RB-STOP-USD-LEN
                 MOVE RF-STOP-USD TO RB-STOP-USD
              END-IF
           ELSE
              IF RB-STOP-STATE = 2 AND RF-STOP-STATE = 2
                 IF RB-STOP-WARN-P = 0 AND RF-STOP-WARN-P = 1
                    MOVE RF-STOP-WARN-LEN TO RB-STOP-WARN-LEN
                    MOVE RF-STOP-WARN TO RB-STOP-WARN
                    MOVE 1 TO RB-STOP-WARN-P
                 END-IF
                 IF RB-STOP-USD-P = 0 AND RF-STOP-USD-P = 1
                    MOVE RF-STOP-USD-LEN TO RB-STOP-USD-LEN
                    MOVE RF-STOP-USD TO RB-STOP-USD
                    MOVE 1 TO RB-STOP-USD-P
                 END-IF
              END-IF
           END-IF.

       R-FILTER-OWN-ROUTES.
           IF R-OWN-ROUTES-SOME = 1
              IF R-OWN-SUB-NONE = 1 AND RB-SUBAGENTS-STATE = 2
                 MOVE 0 TO R-W
                 PERFORM VARYING R-I FROM 1 BY 1
                    UNTIL R-I > RB-SUBAGENTS-COUNT
                    MOVE 0 TO R-FOUND-ANY
                    PERFORM VARYING R-J FROM 1 BY 1
                       UNTIL R-J > RB-ROUTES-COUNT OR R-FOUND-ANY = 1
                       IF RB-SA-LEN(R-I) = RB-RT-LEN(R-J)
                          IF RB-SA-TEXT(R-I)(1:RB-SA-LEN(R-I)) =
                             RB-RT-TEXT(R-J)(1:RB-RT-LEN(R-J))
                             MOVE 1 TO R-FOUND-ANY
                          END-IF
                       END-IF
                    END-PERFORM
                    IF R-FOUND-ANY = 1
                       ADD 1 TO R-W
                       IF R-W NOT = R-I
                          MOVE RB-SA-TEXT(R-I) TO RB-SA-TEXT(R-W)
                          MOVE RB-SA-LEN(R-I) TO RB-SA-LEN(R-W)
                       END-IF
                    END-IF
                 END-PERFORM
                 MOVE R-W TO RB-SUBAGENTS-COUNT
              END-IF
              IF R-OWN-PREF-NONE = 1 AND RB-PREF-STATE = 2
                 MOVE 0 TO R-FOUND-ANY
                 PERFORM VARYING R-J FROM 1 BY 1
                    UNTIL R-J > RB-ROUTES-COUNT OR R-FOUND-ANY = 1
                    IF RB-PREF-LEN = RB-RT-LEN(R-J)
                       IF RB-PREF(1:RB-PREF-LEN) =
                          RB-RT-TEXT(R-J)(1:RB-RT-LEN(R-J))
                          MOVE 1 TO R-FOUND-ANY
                       END-IF
                    END-IF
                 END-PERFORM
                 IF R-FOUND-ANY = 0
                    MOVE 0 TO RB-PREF-STATE
                 END-IF
              END-IF
           END-IF.

       R-CLAMP-LIMITS.
           IF RB-LIMITS-STATE = 2
              MOVE RB-LIM-REQ TO R-VAL
              MOVE RB-LIM-TOOL TO R-VAL2
              MOVE RB-LIM-WALL TO R-VAL3
           ELSE
              MOVE 20 TO R-VAL
              MOVE 40 TO R-VAL2
              MOVE 600 TO R-VAL3
           END-IF
           IF RF-LIMITS-STATE = 2
              IF RF-LIM-REQ < R-VAL
                 MOVE RF-LIM-REQ TO R-VAL
              END-IF
              IF RF-LIM-TOOL < R-VAL2
                 MOVE RF-LIM-TOOL TO R-VAL2
              END-IF
              IF RF-LIM-WALL < R-VAL3
                 MOVE RF-LIM-WALL TO R-VAL3
              END-IF
           ELSE
              IF 20 < R-VAL
                 MOVE 20 TO R-VAL
              END-IF
              IF 40 < R-VAL2
                 MOVE 40 TO R-VAL2
              END-IF
              IF 600 < R-VAL3
                 MOVE 600 TO R-VAL3
              END-IF
           END-IF
           MOVE R-VAL TO RB-LIM-REQ
           MOVE R-VAL2 TO RB-LIM-TOOL
           MOVE R-VAL3 TO RB-LIM-WALL
           IF RB-LIMITS-STATE = 2
              MOVE RB-LIM-SUBREQ TO R-VAL
              MOVE RB-LIM-SEARCH TO R-VAL2
              MOVE RB-LIM-CONC TO R-VAL3
           ELSE
              MOVE 100 TO R-VAL
              MOVE 40 TO R-VAL2
              MOVE 8 TO R-VAL3
           END-IF
           IF RF-LIMITS-STATE = 2
              IF RF-LIM-SUBREQ < R-VAL
                 MOVE RF-LIM-SUBREQ TO R-VAL
              END-IF
              IF RF-LIM-SEARCH < R-VAL2
                 MOVE RF-LIM-SEARCH TO R-VAL2
              END-IF
              IF RF-LIM-CONC < R-VAL3
                 MOVE RF-LIM-CONC TO R-VAL3
              END-IF
           ELSE
              IF 100 < R-VAL
                 MOVE 100 TO R-VAL
              END-IF
              IF 40 < R-VAL2
                 MOVE 40 TO R-VAL2
              END-IF
              IF 8 < R-VAL3
                 MOVE 8 TO R-VAL3
              END-IF
           END-IF
           MOVE R-VAL TO RB-LIM-SUBREQ
           MOVE R-VAL2 TO RB-LIM-SEARCH
           MOVE R-VAL3 TO RB-LIM-CONC
           MOVE 2 TO RB-LIMITS-STATE.

       R-JOIN-PROMPTS.
           MOVE 0 TO R-BLIND
           IF R-NAMELEN = 4 AND R-NAME(1:4) = "talk"
              IF R-FROM NOT = "project"
                 IF RB-VIEW-STATE = 0 OR RB-VIEW-STATE = 1
                    IF RF-VIEW-STATE = 2
                       MOVE 1 TO R-BLIND
                    END-IF
                 END-IF
              END-IF
           END-IF
           MOVE 0 TO R-FIRST-PRESENT
           IF R-WT-PRESENT = 1
              MOVE R-WT(1:R-WT-LEN) TO R-TIN(1:R-WT-LEN)
              MOVE R-WT-LEN TO R-TINLEN
              PERFORM R-PROMPT-HEADING
              IF R-BODY-LEN > 0
                 MOVE 1 TO R-FIRST-PRESENT
                 MOVE R-BODY-LEN TO R-FIRST-LEN
                 MOVE R-BODY(1:R-BODY-LEN)
                   TO R-FIRST(1:R-BODY-LEN)
              END-IF
           END-IF
           IF R-FIRST-PRESENT = 0 AND RF-SYS-STATE = 2
              MOVE 1 TO R-FIRST-PRESENT
              MOVE RF-SYS-LEN TO R-FIRST-LEN
              MOVE RF-SYS(1:RF-SYS-LEN)
                TO R-FIRST(1:RF-SYS-LEN)
           END-IF
           IF R-BLIND = 1
              MOVE 0 TO R-FIRST-PRESENT
           END-IF
           MOVE 0 TO R-SYSJOIN-PRESENT R-SYSJOINLEN
           MOVE SPACES TO R-SYSJOIN
           IF R-FIRST-PRESENT = 1 AND R-TOLD-PRESENT = 1
              COMPUTE R-N = R-FIRST-LEN + 2 + R-TOLD-LEN
              IF R-N > R-CAP-JOIN
                 MOVE 1 TO R-FAIL
                 MOVE SPACES TO R-ERR
           STRING
           "resource_limit: joined system prompt t" DELIMITED BY SIZE
           "oo" DELIMITED BY SIZE
           " large" DELIMITED BY SIZE
           INTO R-ERR
           END-STRING
              ELSE
                 MOVE 1 TO R-SYSJOIN-PRESENT
                 MOVE R-N TO R-SYSJOINLEN
                 IF R-FIRST-LEN > 0
                    MOVE R-FIRST(1:R-FIRST-LEN)
                      TO R-SYSJOIN(1:R-FIRST-LEN)
                 END-IF
                 MOVE X"0A0A" TO R-SYSJOIN(R-FIRST-LEN + 1:2)
                 IF R-TOLD-LEN > 0
                    MOVE R-TOLD(1:R-TOLD-LEN)
                      TO R-SYSJOIN(R-FIRST-LEN + 3:R-TOLD-LEN)
                 END-IF
              END-IF
           ELSE
              IF R-FIRST-PRESENT = 1
                 MOVE 1 TO R-SYSJOIN-PRESENT
                 MOVE R-FIRST-LEN TO R-SYSJOINLEN
                 IF R-FIRST-LEN > 0
                    MOVE R-FIRST(1:R-FIRST-LEN)
                      TO R-SYSJOIN(1:R-FIRST-LEN)
                 END-IF
              ELSE
                 IF R-TOLD-PRESENT = 1
                    MOVE 1 TO R-SYSJOIN-PRESENT
                    MOVE R-TOLD-LEN TO R-SYSJOINLEN
                    IF R-TOLD-LEN > 0
                       MOVE R-TOLD(1:R-TOLD-LEN)
                         TO R-SYSJOIN(1:R-TOLD-LEN)
                    END-IF
                 END-IF
              END-IF
           END-IF
           MOVE 0 TO R-SYSFINAL-PRESENT
           IF R-FAIL = 0 AND R-SYSJOIN-PRESENT = 1 AND
              R-SYSJOINLEN > 0
              MOVE 1 TO R-SYSFINAL-PRESENT
              MOVE R-SYSJOINLEN TO R-SYSFINAL-LEN
              MOVE R-SYSJOIN(1:R-SYSJOINLEN)
                TO R-SYSFINAL(1:R-SYSJOINLEN)
           END-IF.

       R-FILL-RESULT.
           MOVE R-ABOUT-PRESENT TO R-R-ABOUT-PRESENT
           MOVE R-ABOUT-LEN TO R-R-ABOUT-LEN
           MOVE R-ABOUT(1:R-ABOUT-LEN)
             TO R-R-ABOUT(1:R-ABOUT-LEN)
           MOVE R-SYSFINAL-PRESENT TO R-R-SYS-PRESENT
           MOVE R-SYSFINAL-LEN TO R-R-SYS-LEN
           MOVE R-SYSFINAL(1:R-SYSFINAL-LEN)
             TO R-R-SYS(1:R-SYSFINAL-LEN)
           MOVE R-OWNPROMPT-PRESENT TO R-R-OWN-PRESENT
           MOVE R-OWNPROMPT-LEN TO R-R-OWN-LEN
           MOVE R-OWNPROMPT(1:R-OWNPROMPT-LEN)
             TO R-R-OWN(1:R-OWNPROMPT-LEN)
           MOVE R-FINAL-COUNT TO R-R-FILES-COUNT
           PERFORM VARYING R-I FROM 1 BY 1 UNTIL R-I > R-FINAL-COUNT
              MOVE R-FF-PATH(R-I) TO R-RF-PATH(R-I)
              MOVE R-FF-LEN(R-I) TO R-RF-LEN(R-I)
           END-PERFORM
           IF RB-ROUTES-STATE = 2
              MOVE RB-ROUTES-COUNT TO R-R-ROUTES-COUNT
              MOVE RB-ROUTES-TABLE TO R-R-ROUTES-TABLE
           ELSE
              MOVE 0 TO R-R-ROUTES-COUNT
           END-IF
           MOVE 0 TO R-R-PREF-PRESENT
           IF RB-PREF-STATE = 2
              MOVE 1 TO R-R-PREF-PRESENT
              MOVE RB-PREF-LEN TO R-R-PREF-LEN
              MOVE RB-PREF TO R-R-PREF
           END-IF
           MOVE 0 TO R-R-EFFORT-PRESENT
           IF RB-EFFORT-STATE = 2
              MOVE 1 TO R-R-EFFORT-PRESENT
              MOVE RB-EFFORT-LEN TO R-R-EFFORT-LEN
              MOVE RB-EFFORT TO R-R-EFFORT
           END-IF
           MOVE 0 TO R-R-SUB-PRESENT R-R-SUB-COUNT
           IF RB-SUBAGENTS-STATE = 2
              MOVE 1 TO R-R-SUB-PRESENT
              MOVE RB-SUBAGENTS-COUNT TO R-R-SUB-COUNT
              MOVE RB-SUBAGENTS-TABLE TO R-R-SUB-TABLE
           END-IF
           IF RB-DELEGATE-STATE = 2
              MOVE RB-DELEGATE-COUNT TO R-R-DEL-COUNT
              MOVE RB-DELEGATE-TABLE TO R-R-DEL-TABLE
           ELSE
              MOVE 0 TO R-R-DEL-COUNT
           END-IF
           IF RB-AUTO-STATE = 2
              MOVE RB-AUTO-VAL TO R-R-AUTO
           ELSE
              IF R-R-DEL-COUNT > 0
                 MOVE 1 TO R-R-AUTO
              ELSE
                 MOVE 0 TO R-R-AUTO
              END-IF
           END-IF
           MOVE 0 TO R-R-DELEG-PRESENT
           IF RB-DELEGATION-STATE = 2
              MOVE 1 TO R-R-DELEG-PRESENT
              MOVE RB-DELEGATION-LEN TO R-R-DELEG-LEN
              MOVE RB-DELEGATION TO R-R-DELEG
           END-IF
           IF RB-ALLOW-STATE = 2
              MOVE RB-ALLOW-COUNT TO R-R-ALLOW-COUNT
              MOVE RB-ALLOW-TABLE TO R-R-ALLOW-TABLE
           ELSE
              MOVE 0 TO R-R-ALLOW-COUNT
           END-IF
           IF RB-WEB-STATE = 2
              MOVE RB-WEB-VAL TO R-R-WEB
           ELSE
              MOVE 0 TO R-R-WEB
           END-IF
           MOVE 0 TO R-R-SEARCH-PRESENT
           IF RB-SEARCH-STATE = 2
              MOVE 1 TO R-R-SEARCH-PRESENT
              MOVE RB-SEARCH-LEN TO R-R-SEARCH-LEN
              MOVE RB-SEARCH TO R-R-SEARCH
           END-IF
           IF RB-CLARIFY-STATE = 2
              MOVE RB-CLARIFY-VAL TO R-R-CLARIFY
           ELSE
              MOVE 0 TO R-R-CLARIFY
           END-IF
           IF RB-MCP-STATE = 2
              MOVE RB-MCP-COUNT TO R-R-MCP-COUNT
              MOVE RB-MCP-TABLE TO R-R-MCP-TABLE
           ELSE
              MOVE 0 TO R-R-MCP-COUNT
           END-IF
           IF RB-TOOLS-STATE = 2
              MOVE RB-TOOLS-COUNT TO R-R-TOOLS-COUNT
              MOVE RB-TOOLS-TABLE TO R-R-TOOLS-TABLE
           ELSE
              MOVE 0 TO R-R-TOOLS-COUNT
           END-IF
           IF RB-GUIDANCE-STATE = 2
              MOVE RB-GUIDANCE-VAL TO R-R-GUIDANCE
           ELSE
              MOVE 1 TO R-R-GUIDANCE
           END-IF
           MOVE 0 TO R-R-VIEW-PRESENT
           IF RB-VIEW-STATE = 2
              MOVE 1 TO R-R-VIEW-PRESENT
              MOVE RB-VIEW-READ-COUNT TO R-R-VIEW-READ-COUNT
              MOVE RB-VIEW-READ-TABLE TO R-R-VIEW-READ-TABLE
              MOVE RB-VIEW-WRITE-COUNT TO R-R-VIEW-WRITE-COUNT
              MOVE RB-VIEW-WRITE-TABLE TO R-R-VIEW-WRITE-TABLE
              MOVE RB-VIEW-TIMEOUT TO R-R-VIEW-TIMEOUT
              MOVE RB-VIEW-MAXOUT TO R-R-VIEW-MAXOUT
           END-IF
           IF RB-LIMITS-STATE = 2
              MOVE RB-LIM-REQ TO R-R-LIM-REQ
              MOVE RB-LIM-TOOL TO R-R-LIM-TOOL
              MOVE RB-LIM-WALL TO R-R-LIM-WALL
              MOVE RB-LIM-SUBREQ TO R-R-LIM-SUBREQ
              MOVE RB-LIM-SEARCH TO R-R-LIM-SEARCH
              MOVE RB-LIM-CONC TO R-R-LIM-CONC
           ELSE
              MOVE 20 TO R-R-LIM-REQ
              MOVE 40 TO R-R-LIM-TOOL
              MOVE 600 TO R-R-LIM-WALL
              MOVE 100 TO R-R-LIM-SUBREQ
              MOVE 40 TO R-R-LIM-SEARCH
              MOVE 8 TO R-R-LIM-CONC
           END-IF
           IF RB-STOP-STATE = 2
              MOVE RB-STOP-WARN-LEN TO R-R-STOP-WARN-LEN
              MOVE RB-STOP-WARN TO R-R-STOP-WARN
              MOVE RB-STOP-USD-LEN TO R-R-STOP-USD-LEN
              MOVE RB-STOP-USD TO R-R-STOP-USD
           ELSE
              MOVE "1.00" TO R-R-STOP-WARN
              MOVE 4 TO R-R-STOP-WARN-LEN
              MOVE "5.00" TO R-R-STOP-USD
              MOVE 4 TO R-R-STOP-USD-LEN
           END-IF
           MOVE 0 TO R-R-CAN-SUB
           IF R-R-VIEW-PRESENT = 1 OR R-R-WEB = 1 OR
              R-R-SEARCH-PRESENT = 1
              MOVE 1 TO R-R-CAN-SUB
           END-IF
           MOVE SPACES TO R-R-ORIGIN
           MOVE 0 TO R-R-ORIGINLEN
           IF R-FROM NOT = "user" AND R-R-LIKE-PRESENT = 1
              IF R-FROM = "project"
           STRING
           "inherits from " DELIMITED BY SIZE
           R-R-LIKE(1:R-R-LIKE-LEN) DELIMITED BY SIZE
           ", defined in this project" DELIMITED BY SIZE
           INTO R-R-ORIGIN
           END-STRING
              ELSE
           STRING
           "inherits from " DELIMITED BY SIZE
           R-R-LIKE(1:R-R-LIKE-LEN) DELIMITED BY SIZE
           ", built in" DELIMITED BY SIZE
           INTO R-R-ORIGIN
           END-STRING
              END-IF
           ELSE
              IF R-R-LIKE-PRESENT = 1
           STRING
           "inherits from " DELIMITED BY SIZE
           R-R-LIKE(1:R-R-LIKE-LEN) DELIMITED BY SIZE
           INTO R-R-ORIGIN
           END-STRING
              END-IF
           END-IF
           PERFORM VARYING R-I FROM 512 BY -1 UNTIL R-I < 1 OR
              R-R-ORIGIN(R-I:1) NOT = SPACE
              CONTINUE
           END-PERFORM
           MOVE R-I TO R-R-ORIGINLEN.

       R-RESET-RF.
           MOVE 0 TO RF-LIKE-STATE RF-ABOUT-STATE RF-ROUTES-STATE
             RF-PREF-STATE RF-SUBAGENTS-STATE RF-DELEGATE-STATE
             RF-AUTO-STATE RF-DELEGATION-STATE RF-ALLOW-STATE
             RF-WEB-STATE RF-SEARCH-STATE RF-CLARIFY-STATE
             RF-MCP-STATE RF-TOOLS-STATE RF-GUIDANCE-STATE
             RF-SYS-STATE RF-EFFORT-STATE RF-VIEW-STATE
             RF-LIMITS-STATE RF-STOP-STATE
           MOVE 0 TO RF-LIKE-LEN RF-ABOUT-LEN RF-ROUTES-COUNT
             RF-PREF-LEN RF-SUBAGENTS-COUNT RF-DELEGATE-COUNT
             RF-DELEGATION-LEN RF-ALLOW-COUNT RF-SEARCH-LEN
             RF-MCP-COUNT RF-TOOLS-COUNT RF-SYS-LEN RF-EFFORT-LEN
             RF-VIEW-READ-COUNT RF-VIEW-WRITE-COUNT
             RF-LIM-REQ-P RF-LIM-TOOL-P RF-LIM-WALL-P
             RF-LIM-SUBREQ-P RF-LIM-SEARCH-P RF-LIM-CONC-P
             RF-STOP-WARN-P RF-STOP-USD-P
           MOVE 20 TO RF-LIM-REQ
           MOVE 40 TO RF-LIM-TOOL
           MOVE 600 TO RF-LIM-WALL
           MOVE 100 TO RF-LIM-SUBREQ
           MOVE 40 TO RF-LIM-SEARCH
           MOVE 8 TO RF-LIM-CONC
           MOVE 60 TO RF-VIEW-TIMEOUT
           MOVE 16384 TO RF-VIEW-MAXOUT
           MOVE "1.00" TO RF-STOP-WARN
           MOVE 4 TO RF-STOP-WARN-LEN
           MOVE "5.00" TO RF-STOP-USD
           MOVE 4 TO RF-STOP-USD-LEN
           MOVE SPACES TO RF-LIKE RF-ABOUT RF-PREF RF-SEARCH
             RF-SYS RF-EFFORT RF-DELEGATION RF-STOP-WARN
             RF-STOP-USD.

       R-PARSE-ROLE-JSON.
           MOVE 0 TO R-PARSE-FAIL
           MOVE SPACES TO R-PARSE-ERR
           PERFORM R-RESET-RF
           CALL "JSON-PARSE" USING R-SRC R-SRCLEN R-ROOT
             R-JERR R-JERRPOS
           IF R-ROOT = 0
              MOVE 1 TO R-PARSE-FAIL
              PERFORM R-MAP-JSON-ERR
           ELSE
              CALL "JSON-TYPE" USING R-ROOT R-TYPE
              IF R-TYPE NOT = 1
                 MOVE 1 TO R-PARSE-FAIL
                 MOVE "line 1: expected an object" TO R-PARSE-ERR
              ELSE
                 MOVE "helpers" TO R-KEY
                 MOVE 7 TO R-KEYLEN
                 CALL "JSON-FIND" USING R-ROOT R-KEY R-KEYLEN R-CHILD
                 IF R-CHILD NOT = 0
                    MOVE 1 TO R-PARSE-FAIL
                    MOVE """helpers"" is now called ""subagents"";"
                      TO R-PARSE-ERR
           STRING
           R-PARSE-ERR(1:36) DELIMITED BY SIZE
           " rename it in this file" DELIMITED BY SIZE
           INTO R-PARSE-ERR
           END-STRING
                 ELSE
                    MOVE "limits" TO R-KEY
                    MOVE 6 TO R-KEYLEN
                    CALL "JSON-FIND" USING R-ROOT R-KEY R-KEYLEN R-CHILD
                    IF R-CHILD NOT = 0
                       CALL "JSON-TYPE" USING R-CHILD R-TYPE
                       IF R-TYPE = 1
                          MOVE "max_helper_requests" TO R-KEY
                          MOVE 19 TO R-KEYLEN
                          CALL "JSON-FIND" USING R-CHILD R-KEY R-KEYLEN
                            R-CHILD2
                          IF R-CHILD2 NOT = 0
                             MOVE 1 TO R-PARSE-FAIL
                             MOVE """max_helper_requests"" is now"
                               TO R-PARSE-ERR
           STRING
           R-PARSE-ERR(1:28) DELIMITED BY SIZE
           " called ""max_subagent_requests""; ren" DELIMITED BY SIZE
           "ame" DELIMITED BY SIZE
           " it in this file" DELIMITED BY SIZE
           INTO R-PARSE-ERR
           END-STRING
                          END-IF
                       END-IF
                    END-IF
                 END-IF
                 IF R-PARSE-FAIL = 0
                    PERFORM R-PARSE-ROLE-FIELDS
                 END-IF
              END-IF
           END-IF.

       R-MAP-JSON-ERR.
           EVALUATE R-JERR
              WHEN "duplicate_key"
                 MOVE "duplicate JSON key" TO R-PARSE-ERR
              WHEN "empty"
                 MOVE "line 1: unexpected end of file" TO R-PARSE-ERR
              WHEN "unexpected_end"
                 MOVE "line 1: unexpected end of file" TO R-PARSE-ERR
              WHEN OTHER
                 MOVE "line 1: invalid JSON" TO R-PARSE-ERR
           END-EVALUATE.

       R-PARSE-ROLE-FIELDS.
           CALL "JSON-OBJECT-COUNT" USING R-ROOT R-OBJCNT
           PERFORM VARYING R-I FROM 1 BY 1 UNTIL R-I > R-OBJCNT OR
              R-PARSE-FAIL = 1
              CALL "JSON-OBJECT-AT" USING R-ROOT R-I R-CHILD
              CALL "JSON-GET-KEY" USING R-CHILD R-KEY 256 R-KEYLEN
                R-JERR
              CALL "JSON-TYPE" USING R-CHILD R-TYPE
              EVALUATE TRUE
                 WHEN R-KEYLEN = 4 AND R-KEY(1:4) = "like"
                    PERFORM R-PARSE-FIELD-LIKE
                 WHEN R-KEYLEN = 5 AND R-KEY(1:5) = "about"
                    PERFORM R-PARSE-FIELD-ABOUT
                 WHEN R-KEYLEN = 6 AND R-KEY(1:6) = "routes"
                    MOVE 1 TO R-LIST-DEST
                    PERFORM R-PARSE-LIST
                    IF R-PARSE-FAIL = 0
                       MOVE R-LIST-STATE TO RF-ROUTES-STATE
                       MOVE R-LIST-COUNT TO RF-ROUTES-COUNT
                       MOVE R-LIST-TABLE TO RF-ROUTES-TABLE
                    END-IF
                 WHEN R-KEYLEN = 15 AND
                      R-KEY(1:15) = "preferred_model"
                    PERFORM R-PARSE-FIELD-PREF
                 WHEN R-KEYLEN = 9 AND R-KEY(1:9) = "subagents"
                    MOVE 2 TO R-LIST-DEST
                    PERFORM R-PARSE-LIST
                    IF R-PARSE-FAIL = 0
                       MOVE R-LIST-STATE TO RF-SUBAGENTS-STATE
                       MOVE R-LIST-COUNT TO RF-SUBAGENTS-COUNT
                       MOVE R-LIST-TABLE TO RF-SUBAGENTS-TABLE
                    END-IF
                 WHEN R-KEYLEN = 14 AND
                      R-KEY(1:14) = "delegate_roles"
                    MOVE 3 TO R-LIST-DEST
                    PERFORM R-PARSE-LIST
                    IF R-PARSE-FAIL = 0
                       MOVE R-LIST-STATE TO RF-DELEGATE-STATE
                       MOVE R-LIST-COUNT TO RF-DELEGATE-COUNT
                       MOVE R-LIST-TABLE TO RF-DELEGATE-TABLE
                    END-IF
                 WHEN R-KEYLEN = 13 AND
                      R-KEY(1:13) = "auto_delegate"
                    PERFORM R-PARSE-OPT-BOOL
                    IF R-PARSE-FAIL = 0
                       MOVE R-OPT-STATE TO RF-AUTO-STATE
                       MOVE R-OPT-VAL TO RF-AUTO-VAL
                    END-IF
                 WHEN R-KEYLEN = 10 AND R-KEY(1:10) = "delegation"
                    PERFORM R-PARSE-FIELD-DELEGATION
                 WHEN R-KEYLEN = 19 AND
                      R-KEY(1:19) = "allow_project_roles"
                    MOVE 4 TO R-LIST-DEST
                    PERFORM R-PARSE-LIST
                    IF R-PARSE-FAIL = 0
                       MOVE R-LIST-STATE TO RF-ALLOW-STATE
                       MOVE R-LIST-COUNT TO RF-ALLOW-COUNT
                       MOVE R-LIST-TABLE TO RF-ALLOW-TABLE
                    END-IF
                 WHEN R-KEYLEN = 3 AND R-KEY(1:3) = "web"
                    PERFORM R-PARSE-OPT-BOOL
                    IF R-PARSE-FAIL = 0
                       MOVE R-OPT-STATE TO RF-WEB-STATE
                       MOVE R-OPT-VAL TO RF-WEB-VAL
                    END-IF
                 WHEN R-KEYLEN = 6 AND R-KEY(1:6) = "search"
                    PERFORM R-PARSE-FIELD-SEARCH
                 WHEN R-KEYLEN = 7 AND R-KEY(1:7) = "clarify"
                    PERFORM R-PARSE-OPT-BOOL
                    IF R-PARSE-FAIL = 0
                       MOVE R-OPT-STATE TO RF-CLARIFY-STATE
                       MOVE R-OPT-VAL TO RF-CLARIFY-VAL
                    END-IF
                 WHEN R-KEYLEN = 3 AND R-KEY(1:3) = "mcp"
                    MOVE 5 TO R-LIST-DEST
                    PERFORM R-PARSE-LIST
                    IF R-PARSE-FAIL = 0
                       MOVE R-LIST-STATE TO RF-MCP-STATE
                       MOVE R-LIST-COUNT TO RF-MCP-COUNT
                       MOVE R-LIST-TABLE TO RF-MCP-TABLE
                    END-IF
                 WHEN R-KEYLEN = 5 AND R-KEY(1:5) = "tools"
                    MOVE 6 TO R-LIST-DEST
                    PERFORM R-PARSE-LIST
                    IF R-PARSE-FAIL = 0
                       MOVE R-LIST-STATE TO RF-TOOLS-STATE
                       MOVE R-LIST-COUNT TO RF-TOOLS-COUNT
                       MOVE R-LIST-TABLE TO RF-TOOLS-TABLE
                    END-IF
                 WHEN R-KEYLEN = 13 AND
                      R-KEY(1:13) = "tool_guidance"
                    PERFORM R-PARSE-OPT-BOOL
                    IF R-PARSE-FAIL = 0
                       MOVE R-OPT-STATE TO RF-GUIDANCE-STATE
                       MOVE R-OPT-VAL TO RF-GUIDANCE-VAL
                    END-IF
                 WHEN R-KEYLEN = 13 AND
                      R-KEY(1:13) = "system_prompt"
                    PERFORM R-PARSE-FIELD-SYS
                 WHEN R-KEYLEN = 6 AND R-KEY(1:6) = "effort"
                    PERFORM R-PARSE-FIELD-EFFORT
                 WHEN R-KEYLEN = 4 AND R-KEY(1:4) = "view"
                    PERFORM R-PARSE-FIELD-VIEW
                 WHEN R-KEYLEN = 6 AND R-KEY(1:6) = "limits"
                    PERFORM R-PARSE-FIELD-LIMITS
                 WHEN R-KEYLEN = 4 AND R-KEY(1:4) = "stop"
                    PERFORM R-PARSE-FIELD-STOP
                 WHEN OTHER
                    MOVE 1 TO R-PARSE-FAIL
                    MOVE SPACES TO R-PARSE-ERR
           STRING
           "line 1: unknown setting """ DELIMITED BY SIZE
           R-KEY(1:R-KEYLEN) DELIMITED BY SIZE
           """; see skein(1) for the valid names" DELIMITED BY SIZE
           INTO R-PARSE-ERR
           END-STRING
              END-EVALUATE
           END-PERFORM.

       R-PARSE-FIELD-LIKE.
           PERFORM R-PARSE-OPT-STRING
           IF R-PARSE-FAIL = 0
              MOVE R-OPT-STATE TO RF-LIKE-STATE
              IF R-OPT-STATE = 2
                 IF R-STRLEN > 256
                    PERFORM R-PARSE-STR-LIMIT
                 ELSE
                    MOVE R-STRLEN TO RF-LIKE-LEN
                    MOVE R-STR(1:R-STRLEN) TO RF-LIKE(1:R-STRLEN)
                 END-IF
              END-IF
           END-IF.

       R-PARSE-FIELD-ABOUT.
           PERFORM R-PARSE-OPT-STRING
           IF R-PARSE-FAIL = 0
              MOVE R-OPT-STATE TO RF-ABOUT-STATE
              IF R-OPT-STATE = 2
                 IF R-STRLEN > 65536
                    PERFORM R-PARSE-STR-LIMIT
                 ELSE
                    MOVE R-STRLEN TO RF-ABOUT-LEN
                    MOVE R-STR(1:R-STRLEN) TO RF-ABOUT(1:R-STRLEN)
                 END-IF
              END-IF
           END-IF.

       R-PARSE-FIELD-PREF.
           PERFORM R-PARSE-OPT-STRING
           IF R-PARSE-FAIL = 0
              MOVE R-OPT-STATE TO RF-PREF-STATE
              IF R-OPT-STATE = 2
                 IF R-STRLEN > 256
                    PERFORM R-PARSE-STR-LIMIT
                 ELSE
                    MOVE R-STRLEN TO RF-PREF-LEN
                    MOVE R-STR(1:R-STRLEN) TO RF-PREF(1:R-STRLEN)
                 END-IF
              END-IF
           END-IF.

       R-PARSE-FIELD-SEARCH.
           PERFORM R-PARSE-OPT-STRING
           IF R-PARSE-FAIL = 0
              MOVE R-OPT-STATE TO RF-SEARCH-STATE
              IF R-OPT-STATE = 2
                 IF R-STRLEN > 256
                    PERFORM R-PARSE-STR-LIMIT
                 ELSE
                    MOVE R-STRLEN TO RF-SEARCH-LEN
                    MOVE R-STR(1:R-STRLEN)
                      TO RF-SEARCH(1:R-STRLEN)
                 END-IF
              END-IF
           END-IF.

       R-PARSE-FIELD-EFFORT.
           PERFORM R-PARSE-OPT-STRING
           IF R-PARSE-FAIL = 0
              MOVE R-OPT-STATE TO RF-EFFORT-STATE
              IF R-OPT-STATE = 2
                 IF R-STRLEN > 256
                    PERFORM R-PARSE-STR-LIMIT
                 ELSE
                    MOVE R-STRLEN TO RF-EFFORT-LEN
                    MOVE R-STR(1:R-STRLEN)
                      TO RF-EFFORT(1:R-STRLEN)
                 END-IF
              END-IF
           END-IF.

       R-PARSE-FIELD-SYS.
           PERFORM R-PARSE-OPT-STRING
           IF R-PARSE-FAIL = 0
              MOVE R-OPT-STATE TO RF-SYS-STATE
              IF R-OPT-STATE = 2
                 IF R-STRLEN > 65536
                    PERFORM R-PARSE-STR-LIMIT
                 ELSE
                    MOVE R-STRLEN TO RF-SYS-LEN
                    MOVE R-STR(1:R-STRLEN) TO RF-SYS(1:R-STRLEN)
                 END-IF
              END-IF
           END-IF.

       R-PARSE-FIELD-DELEGATION.
           PERFORM R-PARSE-OPT-STRING
           IF R-PARSE-FAIL = 0
              MOVE R-OPT-STATE TO RF-DELEGATION-STATE
              IF R-OPT-STATE = 2
                 IF R-STRLEN > 16
                    PERFORM R-PARSE-STR-LIMIT
                 ELSE
                    IF NOT ((R-STRLEN = 6 AND
                       R-STR(1:6) = "manual") OR
                       (R-STRLEN = 9 AND
                        R-STR(1:9) = "selective") OR
                       (R-STRLEN = 8 AND
                        R-STR(1:8) = "balanced") OR
                       (R-STRLEN = 10 AND
                        R-STR(1:10) = "aggressive"))
                       MOVE 1 TO R-PARSE-FAIL
                       MOVE SPACES TO R-PARSE-ERR
           STRING
           "line 1: unknown value """ DELIMITED BY SIZE
           R-STR(1:R-STRLEN) DELIMITED BY SIZE
           """; valid names: manual, selective, " DELIMITED BY SIZE
           "balanced, aggressive" DELIMITED BY SIZE
           INTO R-PARSE-ERR
           END-STRING
                    ELSE
                       MOVE R-STRLEN TO RF-DELEGATION-LEN
                       MOVE R-STR(1:R-STRLEN)
                         TO RF-DELEGATION(1:R-STRLEN)
                    END-IF
                 END-IF
              END-IF
           END-IF.

       R-PARSE-OPT-STRING.
           MOVE 0 TO R-OPT-STATE
           CALL "JSON-TYPE" USING R-CHILD R-TYPE
           IF R-TYPE = 7
              MOVE 1 TO R-OPT-STATE
           ELSE
              IF R-TYPE NOT = 3
                 MOVE 1 TO R-PARSE-FAIL
                 MOVE "line 1: expected a string in quotes"
                   TO R-PARSE-ERR
              ELSE
                 CALL "JSON-GET-STRING" USING R-CHILD R-STR 1048576
                   R-STRLEN R-JERR
                 IF R-JERR NOT = SPACES
                    MOVE 1 TO R-PARSE-FAIL
                    MOVE "resource_limit: string too long"
                      TO R-PARSE-ERR
                 ELSE
                    MOVE 2 TO R-OPT-STATE
                 END-IF
              END-IF
           END-IF.

       R-PARSE-OPT-BOOL.
           MOVE 0 TO R-OPT-STATE R-OPT-VAL
           CALL "JSON-TYPE" USING R-CHILD R-TYPE
           EVALUATE R-TYPE
              WHEN 7
                 MOVE 1 TO R-OPT-STATE
              WHEN 5
                 MOVE 2 TO R-OPT-STATE
                 MOVE 1 TO R-OPT-VAL
              WHEN 6
                 MOVE 2 TO R-OPT-STATE
                 MOVE 0 TO R-OPT-VAL
              WHEN OTHER
                 MOVE 1 TO R-PARSE-FAIL
                 MOVE "line 1: expected a boolean" TO R-PARSE-ERR
           END-EVALUATE.

       R-PARSE-LIST.
           MOVE 0 TO R-LIST-STATE R-LIST-COUNT
           CALL "JSON-TYPE" USING R-CHILD R-TYPE
           IF R-TYPE = 7
              MOVE 1 TO R-LIST-STATE
           ELSE
              IF R-TYPE NOT = 2
                 MOVE 1 TO R-PARSE-FAIL
                 MOVE "line 1: expected a list in [ ]" TO R-PARSE-ERR
              ELSE
                 MOVE 2 TO R-LIST-STATE
                 CALL "JSON-ARRAY-COUNT" USING R-CHILD R-CNT
                 PERFORM VARYING R-J FROM 1 BY 1 UNTIL R-J > R-CNT OR
                    R-PARSE-FAIL = 1
                    CALL "JSON-ARRAY-AT" USING R-CHILD R-J R-ITEM
                    CALL "JSON-TYPE" USING R-ITEM R-TYPE
                    IF R-TYPE NOT = 3
                       MOVE 1 TO R-PARSE-FAIL
                       MOVE "line 1: expected a string in quotes"
                         TO R-PARSE-ERR
                    ELSE
                       CALL "JSON-GET-STRING" USING R-ITEM R-STR 256
                         R-STRLEN R-JERR
                       IF R-JERR NOT = SPACES
                          MOVE 1 TO R-PARSE-FAIL
                          MOVE "resource_limit: role list entry too"
                            TO R-PARSE-ERR
           STRING
           R-PARSE-ERR(1:35) DELIMITED BY SIZE
           " large" DELIMITED BY SIZE
           INTO R-PARSE-ERR
           END-STRING
                       ELSE
                          IF R-LIST-COUNT >= 64
                             MOVE 1 TO R-PARSE-FAIL
                             MOVE "resource_limit: too many role list"
                               TO R-PARSE-ERR
           STRING
           R-PARSE-ERR(1:34) DELIMITED BY SIZE
           " entries" DELIMITED BY SIZE
           INTO R-PARSE-ERR
           END-STRING
                          ELSE
                             ADD 1 TO R-LIST-COUNT
                             MOVE R-STRLEN TO
                               R-LT-LEN(R-LIST-COUNT)
                             IF R-STRLEN > 0
                                MOVE R-STR(1:R-STRLEN) TO
                                  R-LT-TEXT(R-LIST-COUNT)(1:R-STRLEN)
                             END-IF
                          END-IF
                       END-IF
                    END-IF
                 END-PERFORM
              END-IF
           END-IF.

       R-PARSE-FIELD-VIEW.
           MOVE 0 TO RF-VIEW-READ-COUNT RF-VIEW-WRITE-COUNT
           MOVE 60 TO RF-VIEW-TIMEOUT
           MOVE 16384 TO RF-VIEW-MAXOUT
           CALL "JSON-TYPE" USING R-CHILD R-TYPE
           IF R-TYPE = 7
              MOVE 1 TO RF-VIEW-STATE
           ELSE
              IF R-TYPE NOT = 1
                 MOVE 1 TO R-PARSE-FAIL
                 MOVE "line 1: expected an object" TO R-PARSE-ERR
              ELSE
                 MOVE 2 TO RF-VIEW-STATE
                 MOVE 0 TO R-FOUND-ANY
                 CALL "JSON-OBJECT-COUNT" USING R-CHILD R-SUBCNT
                 PERFORM VARYING R-J FROM 1 BY 1 UNTIL R-J > R-SUBCNT OR
                    R-PARSE-FAIL = 1
                    CALL "JSON-OBJECT-AT" USING R-CHILD R-J R-ITEM
                    CALL "JSON-GET-KEY" USING R-ITEM R-KEY 256
                      R-KEYLEN R-JERR
                    EVALUATE TRUE
                       WHEN R-KEYLEN = 4 AND R-KEY(1:4) = "read"
                          MOVE 1 TO R-FOUND-ANY
                          MOVE R-ITEM TO R-CHILD2
                          PERFORM R-PARSE-PATH-LIST
                          IF R-PARSE-FAIL = 0
                             MOVE R-PL-COUNT TO RF-VIEW-READ-COUNT
                             MOVE R-PL-TABLE TO RF-VIEW-READ-TABLE
                          END-IF
                       WHEN R-KEYLEN = 5 AND R-KEY(1:5) = "write"
                          MOVE R-ITEM TO R-CHILD2
                          PERFORM R-PARSE-PATH-LIST
                          IF R-PARSE-FAIL = 0
                             MOVE R-PL-COUNT TO RF-VIEW-WRITE-COUNT
                             MOVE R-PL-TABLE TO RF-VIEW-WRITE-TABLE
                          END-IF
                       WHEN R-KEYLEN = 15 AND
                            R-KEY(1:15) = "timeout_seconds"
                          PERFORM R-PARSE-U64-NODE
                          IF R-PARSE-FAIL = 0
                             MOVE R-VAL TO RF-VIEW-TIMEOUT
                          END-IF
                       WHEN R-KEYLEN = 16 AND
                            R-KEY(1:16) = "max_output_bytes"
                          PERFORM R-PARSE-U64-NODE
                          IF R-PARSE-FAIL = 0
                             MOVE R-VAL TO RF-VIEW-MAXOUT
                          END-IF
                       WHEN OTHER
                          MOVE 1 TO R-PARSE-FAIL
                          MOVE SPACES TO R-PARSE-ERR
           STRING
           "line 1: unknown setting """ DELIMITED BY SIZE
           R-KEY(1:R-KEYLEN) DELIMITED BY SIZE
           """; valid names: read," DELIMITED BY SIZE
           " write, timeout_seconds, max_output_by" DELIMITED BY SIZE
           "tes" DELIMITED BY SIZE
           INTO R-PARSE-ERR
           END-STRING
                    END-EVALUATE
                 END-PERFORM
                 IF R-PARSE-FAIL = 0 AND R-FOUND-ANY = 0
                    MOVE 1 TO R-PARSE-FAIL
                    MOVE "line 1: the setting ""read"" is missing"
                      TO R-PARSE-ERR
                 END-IF
              END-IF
           END-IF.

       R-PARSE-PATH-LIST.
           MOVE 0 TO R-PL-COUNT
           CALL "JSON-TYPE" USING R-CHILD2 R-TYPE
           IF R-TYPE NOT = 2
              MOVE 1 TO R-PARSE-FAIL
              MOVE "line 1: expected a list in [ ]" TO R-PARSE-ERR
           ELSE
              CALL "JSON-ARRAY-COUNT" USING R-CHILD2 R-CNT
              PERFORM VARYING R-K FROM 1 BY 1 UNTIL R-K > R-CNT OR
                 R-PARSE-FAIL = 1
                 CALL "JSON-ARRAY-AT" USING R-CHILD2 R-K R-ITEM
                 CALL "JSON-TYPE" USING R-ITEM R-TYPE
                 IF R-TYPE NOT = 3
                    MOVE 1 TO R-PARSE-FAIL
                    MOVE "line 1: expected a string in quotes"
                      TO R-PARSE-ERR
                 ELSE
                    CALL "JSON-GET-STRING" USING R-ITEM R-STR 4096
                      R-STRLEN R-JERR
                    IF R-JERR NOT = SPACES
                       MOVE 1 TO R-PARSE-FAIL
                       MOVE "resource_limit: view path too long"
                         TO R-PARSE-ERR
                    ELSE
                       IF R-PL-COUNT >= 32
                          MOVE 1 TO R-PARSE-FAIL
                          MOVE "resource_limit: view list exceeds 32"
                            TO R-PARSE-ERR
           STRING
           R-PARSE-ERR(1:36) DELIMITED BY SIZE
           " directories" DELIMITED BY SIZE
           INTO R-PARSE-ERR
           END-STRING
                       ELSE
                          ADD 1 TO R-PL-COUNT
                          MOVE R-STRLEN TO R-PL-LEN(R-PL-COUNT)
                          IF R-STRLEN > 0
                             MOVE R-STR(1:R-STRLEN) TO
                               R-PL-TEXT(R-PL-COUNT)(1:R-STRLEN)
                          END-IF
                       END-IF
                    END-IF
                 END-IF
              END-PERFORM
           END-IF.

       R-PARSE-U64-NODE.
           CALL "JSON-TYPE" USING R-ITEM R-TYPE
           IF R-TYPE NOT = 4
              MOVE 1 TO R-PARSE-FAIL
              MOVE "line 1: expected a whole number" TO R-PARSE-ERR
           ELSE
              CALL "JSON-GET-INT" USING R-ITEM R-VAL R-OK
              IF R-OK NOT = 1 OR R-VAL < 0
                 MOVE 1 TO R-PARSE-FAIL
                 MOVE "line 1: expected a whole number" TO R-PARSE-ERR
              END-IF
           END-IF.

       R-PARSE-FIELD-LIMITS.
           MOVE 20 TO RF-LIM-REQ
           MOVE 40 TO RF-LIM-TOOL
           MOVE 600 TO RF-LIM-WALL
           MOVE 100 TO RF-LIM-SUBREQ
           MOVE 40 TO RF-LIM-SEARCH
           MOVE 8 TO RF-LIM-CONC
           MOVE 0 TO RF-LIM-REQ-P RF-LIM-TOOL-P RF-LIM-WALL-P
             RF-LIM-SUBREQ-P RF-LIM-SEARCH-P RF-LIM-CONC-P
           CALL "JSON-TYPE" USING R-CHILD R-TYPE
           IF R-TYPE = 7
              MOVE 1 TO RF-LIMITS-STATE
           ELSE
              IF R-TYPE NOT = 1
                 MOVE 1 TO R-PARSE-FAIL
                 MOVE "line 1: expected an object" TO R-PARSE-ERR
              ELSE
                 MOVE 2 TO RF-LIMITS-STATE
                 CALL "JSON-OBJECT-COUNT" USING R-CHILD R-SUBCNT
                 PERFORM VARYING R-J FROM 1 BY 1 UNTIL R-J > R-SUBCNT OR
                    R-PARSE-FAIL = 1
                    CALL "JSON-OBJECT-AT" USING R-CHILD R-J R-ITEM
                    CALL "JSON-GET-KEY" USING R-ITEM R-KEY 256
                      R-KEYLEN R-JERR
                    EVALUATE TRUE
                       WHEN R-KEYLEN = 12 AND
                            R-KEY(1:12) = "max_requests"
                          PERFORM R-PARSE-U64-NODE
                          IF R-PARSE-FAIL = 0
                             MOVE R-VAL TO RF-LIM-REQ
                             MOVE 1 TO RF-LIM-REQ-P
                          END-IF
                       WHEN R-KEYLEN = 14 AND
                            R-KEY(1:14) = "max_tool_calls"
                          PERFORM R-PARSE-U64-NODE
                          IF R-PARSE-FAIL = 0
                             MOVE R-VAL TO RF-LIM-TOOL
                             MOVE 1 TO RF-LIM-TOOL-P
                          END-IF
                       WHEN R-KEYLEN = 16 AND
                            R-KEY(1:16) = "max_wall_seconds"
                          PERFORM R-PARSE-U64-NODE
                          IF R-PARSE-FAIL = 0
                             MOVE R-VAL TO RF-LIM-WALL
                             MOVE 1 TO RF-LIM-WALL-P
                          END-IF
                       WHEN R-KEYLEN = 21 AND
                            R-KEY(1:21) = "max_subagent_requests"
                          PERFORM R-PARSE-U64-NODE
                          IF R-PARSE-FAIL = 0
                             MOVE R-VAL TO RF-LIM-SUBREQ
                             MOVE 1 TO RF-LIM-SUBREQ-P
                          END-IF
                       WHEN R-KEYLEN = 12 AND
                            R-KEY(1:12) = "max_searches"
                          PERFORM R-PARSE-U64-NODE
                          IF R-PARSE-FAIL = 0
                             MOVE R-VAL TO RF-LIM-SEARCH
                             MOVE 1 TO RF-LIM-SEARCH-P
                          END-IF
                       WHEN R-KEYLEN = 24 AND
                            R-KEY(1:24) = "max_subagent_concurrency"
                          PERFORM R-PARSE-U64-NODE
                          IF R-PARSE-FAIL = 0
                             MOVE R-VAL TO RF-LIM-CONC
                             MOVE 1 TO RF-LIM-CONC-P
                          END-IF
                       WHEN OTHER
                          MOVE 1 TO R-PARSE-FAIL
                          MOVE SPACES TO R-PARSE-ERR
           STRING
           "line 1: unknown setting """ DELIMITED BY SIZE
           R-KEY(1:R-KEYLEN) DELIMITED BY SIZE
           """; valid names: max_requests, " DELIMITED BY SIZE
           "max_tool_calls, max_wall_seconds, " DELIMITED BY SIZE
           "max_subagent_requests, max_searches, " DELIMITED BY SIZE
           "max_subagent_concurrency" DELIMITED BY SIZE
           INTO R-PARSE-ERR
           END-STRING
                    END-EVALUATE
                 END-PERFORM
              END-IF
           END-IF.

       R-PARSE-FIELD-STOP.
           MOVE "1.00" TO RF-STOP-WARN
           MOVE 4 TO RF-STOP-WARN-LEN
           MOVE "5.00" TO RF-STOP-USD
           MOVE 4 TO RF-STOP-USD-LEN
           MOVE 0 TO RF-STOP-WARN-P RF-STOP-USD-P
           CALL "JSON-TYPE" USING R-CHILD R-TYPE
           IF R-TYPE = 7
              MOVE 1 TO RF-STOP-STATE
           ELSE
              IF R-TYPE NOT = 1
                 MOVE 1 TO R-PARSE-FAIL
                 MOVE "line 1: expected an object" TO R-PARSE-ERR
              ELSE
                 MOVE 2 TO RF-STOP-STATE
                 CALL "JSON-OBJECT-COUNT" USING R-CHILD R-SUBCNT
                 PERFORM VARYING R-J FROM 1 BY 1 UNTIL R-J > R-SUBCNT OR
                    R-PARSE-FAIL = 1
                    CALL "JSON-OBJECT-AT" USING R-CHILD R-J R-ITEM
                    CALL "JSON-GET-KEY" USING R-ITEM R-KEY 256
                      R-KEYLEN R-JERR
                    IF R-KEYLEN = 8 AND R-KEY(1:8) = "warn_usd"
                       PERFORM R-PARSE-STOP-STR
                       IF R-PARSE-FAIL = 0
                          MOVE R-STRLEN TO RF-STOP-WARN-LEN
                          MOVE R-STR(1:R-STRLEN) TO RF-STOP-WARN
                          MOVE 1 TO RF-STOP-WARN-P
                       END-IF
                    ELSE
                       IF R-KEYLEN = 8 AND
                          R-KEY(1:8) = "stop_usd"
                          PERFORM R-PARSE-STOP-STR
                          IF R-PARSE-FAIL = 0
                             MOVE R-STRLEN TO RF-STOP-USD-LEN
                             MOVE R-STR(1:R-STRLEN) TO RF-STOP-USD
                             MOVE 1 TO RF-STOP-USD-P
                          END-IF
                       ELSE
                          MOVE 1 TO R-PARSE-FAIL
                          MOVE SPACES TO R-PARSE-ERR
           STRING
           "line 1: unknown setting """ DELIMITED BY SIZE
           R-KEY(1:R-KEYLEN) DELIMITED BY SIZE
           """; valid names: warn_usd, stop_usd" DELIMITED BY SIZE
           INTO R-PARSE-ERR
           END-STRING
                       END-IF
                    END-IF
                 END-PERFORM
              END-IF
           END-IF.

       R-PARSE-STOP-STR.
           CALL "JSON-TYPE" USING R-ITEM R-TYPE
           IF R-TYPE NOT = 3
              MOVE 1 TO R-PARSE-FAIL
              MOVE "line 1: expected a string in quotes"
                TO R-PARSE-ERR
           ELSE
              CALL "JSON-GET-STRING" USING R-ITEM R-STR 64 R-STRLEN
                R-JERR
              IF R-JERR NOT = SPACES
                 MOVE 1 TO R-PARSE-FAIL
                 MOVE "resource_limit: stop string too long"
                   TO R-PARSE-ERR
              END-IF
           END-IF.

       R-PARSE-STR-LIMIT.
           MOVE 1 TO R-PARSE-FAIL
           MOVE "resource_limit: string too long" TO R-PARSE-ERR.

       R-FMT-INT.
           MOVE R-VAL TO R-FMT-D
           MOVE R-FMT-D TO R-FMT-X
           MOVE SPACES TO R-STR
           MOVE 0 TO R-STRLEN
           PERFORM VARYING R-I FROM 1 BY 1 UNTIL R-I > 18
              IF R-STRLEN = 0
                 IF R-FMT-X(R-I:1) NOT = SPACE
                    ADD 1 TO R-STRLEN
                    MOVE R-FMT-X(R-I:1) TO R-STR(R-STRLEN:1)
                 END-IF
              ELSE
                 ADD 1 TO R-STRLEN
                 MOVE R-FMT-X(R-I:1) TO R-STR(R-STRLEN:1)
              END-IF
           END-PERFORM
           IF R-STRLEN = 0
              MOVE "0" TO R-STR(1:1)
              MOVE 1 TO R-STRLEN
           END-IF.

       R-OUT-RESET.
           MOVE 0 TO R-OUTLEN R-FAIL
           MOVE SPACES TO R-OUT R-ERR.

       R-OUT-RAW.
           IF R-FAIL = 0
              IF R-OUTLEN + R-STRLEN > R-OUTMAX
                 MOVE 1 TO R-FAIL
                 MOVE "resource_limit: canonical role JSON too large"
                   TO R-ERR
              ELSE
                 IF R-STRLEN > 0
                    MOVE R-STR(1:R-STRLEN)
                      TO R-OUT(R-OUTLEN + 1:R-STRLEN)
                    ADD R-STRLEN TO R-OUTLEN
                 END-IF
              END-IF
           END-IF.

       R-OUT-LIT.
           MOVE SPACES TO R-STR
           MOVE 0 TO R-STRLEN
           PERFORM VARYING R-LITI FROM 512 BY -1 UNTIL R-LITI < 1 OR
              R-LIT(R-LITI:1) NOT = SPACE
              CONTINUE
           END-PERFORM
           IF R-LITI > 0
              MOVE R-LITI TO R-STRLEN
              MOVE R-LIT(1:R-STRLEN) TO R-STR(1:R-STRLEN)
           END-IF
           PERFORM R-OUT-RAW.

       R-OUT-STR.
           IF R-FAIL = 0
              CALL "JSON-ESCAPE" USING R-STR R-STRLEN R-ESC R-OUTMAX
                R-ESCLEN R-JERR
              IF R-JERR NOT = SPACES
                 MOVE 1 TO R-FAIL
                 MOVE "resource_limit: canonical role JSON too large"
                   TO R-ERR
              ELSE
                 IF R-OUTLEN + R-ESCLEN + 2 > R-OUTMAX
                    MOVE 1 TO R-FAIL
                    MOVE "resource_limit: canonical role JSON too"
                      TO R-ERR
           STRING
           R-ERR(1:39) DELIMITED BY SIZE
           " large" DELIMITED BY SIZE
           INTO R-ERR
           END-STRING
                 ELSE
                    MOVE '"' TO R-OUT(R-OUTLEN + 1:1)
                    ADD 1 TO R-OUTLEN
                    IF R-ESCLEN > 0
                       MOVE R-ESC(1:R-ESCLEN)
                         TO R-OUT(R-OUTLEN + 1:R-ESCLEN)
                       ADD R-ESCLEN TO R-OUTLEN
                    END-IF
                    MOVE '"' TO R-OUT(R-OUTLEN + 1:1)
                    ADD 1 TO R-OUTLEN
                 END-IF
              END-IF
           END-IF.

       R-OUT-INT.
           PERFORM R-FMT-INT
           PERFORM R-OUT-RAW.

       R-OUT-BOOL.
           IF R-BOOL = 1
              MOVE "true" TO R-LIT
           ELSE
              MOVE "false" TO R-LIT
           END-IF
           PERFORM R-OUT-LIT.

       R-OUT-OPT-STR.
           IF R-OPT-STATE = 1
              PERFORM R-OUT-STR
           ELSE
              MOVE "null" TO R-LIT
              PERFORM R-OUT-LIT
           END-IF.

       R-OUT-ARR.
           MOVE "[" TO R-LIT
           PERFORM R-OUT-LIT
           PERFORM VARYING R-ARI FROM 1 BY 1 UNTIL R-ARI > R-ARR-COUNT
              IF R-ARI > 1
                 MOVE "," TO R-LIT
                 PERFORM R-OUT-LIT
              END-IF
              IF R-AE-LEN(R-ARI) > 0
                 MOVE R-AE-TEXT(R-ARI)(1:R-AE-LEN(R-ARI))
                   TO R-STR(1:R-AE-LEN(R-ARI))
              END-IF
              MOVE R-AE-LEN(R-ARI) TO R-STRLEN
              PERFORM R-OUT-STR
           END-PERFORM
           MOVE "]" TO R-LIT
           PERFORM R-OUT-LIT.

       R-OUT-PATH-ARR.
           MOVE "[" TO R-LIT
           PERFORM R-OUT-LIT
           PERFORM VARYING R-PAI FROM 1 BY 1
              UNTIL R-PAI > R-PATH-ARR-COUNT
              IF R-PAI > 1
                 MOVE "," TO R-LIT
                 PERFORM R-OUT-LIT
              END-IF
              IF R-PAE-LEN(R-PAI) > 0
                 MOVE R-PAE-TEXT(R-PAI)(1:R-PAE-LEN(R-PAI))
                   TO R-STR(1:R-PAE-LEN(R-PAI))
              END-IF
              MOVE R-PAE-LEN(R-PAI) TO R-STRLEN
              PERFORM R-OUT-STR
           END-PERFORM
           MOVE "]" TO R-LIT
           PERFORM R-OUT-LIT.

       R-BUILD-ROLE-JSON.
           PERFORM R-OUT-RESET
           MOVE "{" TO R-LIT
           PERFORM R-OUT-LIT
           IF R-FROM = "user"
              MOVE '"from":"user",' TO R-LIT
           ELSE
              IF R-FROM = "project"
                 MOVE '"from":"project",' TO R-LIT
              ELSE
                 MOVE '"from":"skein",' TO R-LIT
              END-IF
           END-IF
           PERFORM R-OUT-LIT
           MOVE '"like":' TO R-LIT
           PERFORM R-OUT-LIT
           MOVE R-R-LIKE-PRESENT TO R-OPT-STATE
           IF R-R-LIKE-PRESENT = 1
              MOVE R-R-LIKE(1:R-R-LIKE-LEN)
                TO R-STR(1:R-R-LIKE-LEN)
              MOVE R-R-LIKE-LEN TO R-STRLEN
           END-IF
           PERFORM R-OUT-OPT-STR
           MOVE ',"files":' TO R-LIT
           PERFORM R-OUT-LIT
           MOVE R-R-FILES-COUNT TO R-PATH-ARR-COUNT
           PERFORM VARYING R-I FROM 1 BY 1
              UNTIL R-I > R-R-FILES-COUNT
              MOVE R-RF-PATH(R-I) TO R-PAE-TEXT(R-I)
              MOVE R-RF-LEN(R-I) TO R-PAE-LEN(R-I)
           END-PERFORM
           PERFORM R-OUT-PATH-ARR
           MOVE ',"about":' TO R-LIT
           PERFORM R-OUT-LIT
           MOVE R-R-ABOUT-PRESENT TO R-OPT-STATE
           IF R-R-ABOUT-PRESENT = 1
              MOVE R-R-ABOUT(1:R-R-ABOUT-LEN)
                TO R-STR(1:R-R-ABOUT-LEN)
              MOVE R-R-ABOUT-LEN TO R-STRLEN
           END-IF
           PERFORM R-OUT-OPT-STR
           MOVE ',"routes":' TO R-LIT
           PERFORM R-OUT-LIT
           MOVE R-R-ROUTES-COUNT TO R-ARR-COUNT
           MOVE R-R-ROUTES-TABLE TO R-ARR
           PERFORM R-OUT-ARR
           MOVE ',"preferred_model":' TO R-LIT
           PERFORM R-OUT-LIT
           MOVE R-R-PREF-PRESENT TO R-OPT-STATE
           IF R-R-PREF-PRESENT = 1
              MOVE R-R-PREF TO R-STR
              MOVE R-R-PREF-LEN TO R-STRLEN
           END-IF
           PERFORM R-OUT-OPT-STR
           MOVE ',"effort":' TO R-LIT
           PERFORM R-OUT-LIT
           MOVE R-R-EFFORT-PRESENT TO R-OPT-STATE
           IF R-R-EFFORT-PRESENT = 1
              MOVE R-R-EFFORT TO R-STR
              MOVE R-R-EFFORT-LEN TO R-STRLEN
           END-IF
           PERFORM R-OUT-OPT-STR
           MOVE ',"delegate_roles":' TO R-LIT
           PERFORM R-OUT-LIT
           MOVE R-R-DEL-COUNT TO R-ARR-COUNT
           MOVE R-R-DEL-TABLE TO R-ARR
           PERFORM R-OUT-ARR
           MOVE ',"auto_delegate":' TO R-LIT
           PERFORM R-OUT-LIT
           MOVE R-R-AUTO TO R-BOOL
           PERFORM R-OUT-BOOL
           MOVE ',"delegation":' TO R-LIT
           PERFORM R-OUT-LIT
           MOVE R-R-DELEG-PRESENT TO R-OPT-STATE
           IF R-R-DELEG-PRESENT = 1
              MOVE R-R-DELEG TO R-STR
              MOVE R-R-DELEG-LEN TO R-STRLEN
           END-IF
           PERFORM R-OUT-OPT-STR
           MOVE ',"allow_project_roles":' TO R-LIT
           PERFORM R-OUT-LIT
           MOVE R-R-ALLOW-COUNT TO R-ARR-COUNT
           MOVE R-R-ALLOW-TABLE TO R-ARR
           PERFORM R-OUT-ARR
           MOVE ',"web":' TO R-LIT
           PERFORM R-OUT-LIT
           MOVE R-R-WEB TO R-BOOL
           PERFORM R-OUT-BOOL
           MOVE ',"search":' TO R-LIT
           PERFORM R-OUT-LIT
           MOVE R-R-SEARCH-PRESENT TO R-OPT-STATE
           IF R-R-SEARCH-PRESENT = 1
              MOVE R-R-SEARCH TO R-STR
              MOVE R-R-SEARCH-LEN TO R-STRLEN
           END-IF
           PERFORM R-OUT-OPT-STR
           MOVE ',"clarify":' TO R-LIT
           PERFORM R-OUT-LIT
           MOVE R-R-CLARIFY TO R-BOOL
           PERFORM R-OUT-BOOL
           MOVE ',"mcp":' TO R-LIT
           PERFORM R-OUT-LIT
           MOVE R-R-MCP-COUNT TO R-ARR-COUNT
           MOVE R-R-MCP-TABLE TO R-ARR
           PERFORM R-OUT-ARR
           MOVE ',"tools":' TO R-LIT
           PERFORM R-OUT-LIT
           MOVE R-R-TOOLS-COUNT TO R-ARR-COUNT
           MOVE R-R-TOOLS-TABLE TO R-ARR
           PERFORM R-OUT-ARR
           MOVE ',"tool_guidance":' TO R-LIT
           PERFORM R-OUT-LIT
           MOVE R-R-GUIDANCE TO R-BOOL
           PERFORM R-OUT-BOOL
           MOVE ',"system_prompt":' TO R-LIT
           PERFORM R-OUT-LIT
           MOVE R-R-SYS-PRESENT TO R-OPT-STATE
           IF R-R-SYS-PRESENT = 1
              MOVE R-R-SYS(1:R-R-SYS-LEN)
                TO R-STR(1:R-R-SYS-LEN)
              MOVE R-R-SYS-LEN TO R-STRLEN
           END-IF
           PERFORM R-OUT-OPT-STR
           MOVE ',"own_prompt":' TO R-LIT
           PERFORM R-OUT-LIT
           MOVE R-R-OWN-PRESENT TO R-OPT-STATE
           IF R-R-OWN-PRESENT = 1
              MOVE R-R-OWN(1:R-R-OWN-LEN)
                TO R-STR(1:R-R-OWN-LEN)
              MOVE R-R-OWN-LEN TO R-STRLEN
           END-IF
           PERFORM R-OUT-OPT-STR
           MOVE ',"view":' TO R-LIT
           PERFORM R-OUT-LIT
           IF R-R-VIEW-PRESENT = 1
              MOVE '{"read":' TO R-LIT
              PERFORM R-OUT-LIT
              MOVE R-R-VIEW-READ-COUNT TO R-PATH-ARR-COUNT
              MOVE R-R-VIEW-READ-TABLE TO R-PATH-ARR
              PERFORM R-OUT-PATH-ARR
              MOVE ',"write":' TO R-LIT
              PERFORM R-OUT-LIT
              MOVE R-R-VIEW-WRITE-COUNT TO R-PATH-ARR-COUNT
              MOVE R-R-VIEW-WRITE-TABLE TO R-PATH-ARR
              PERFORM R-OUT-PATH-ARR
              MOVE ',"timeout_seconds":' TO R-LIT
              PERFORM R-OUT-LIT
              MOVE R-R-VIEW-TIMEOUT TO R-VAL
              PERFORM R-OUT-INT
              MOVE ',"max_output_bytes":' TO R-LIT
              PERFORM R-OUT-LIT
              MOVE R-R-VIEW-MAXOUT TO R-VAL
              PERFORM R-OUT-INT
              MOVE "}" TO R-LIT
              PERFORM R-OUT-LIT
           ELSE
              MOVE "null" TO R-LIT
              PERFORM R-OUT-LIT
           END-IF
           MOVE ',"limits":{"max_requests":' TO R-LIT
           PERFORM R-OUT-LIT
           MOVE R-R-LIM-REQ TO R-VAL
           PERFORM R-OUT-INT
           MOVE ',"max_tool_calls":' TO R-LIT
           PERFORM R-OUT-LIT
           MOVE R-R-LIM-TOOL TO R-VAL
           PERFORM R-OUT-INT
           MOVE ',"max_wall_seconds":' TO R-LIT
           PERFORM R-OUT-LIT
           MOVE R-R-LIM-WALL TO R-VAL
           PERFORM R-OUT-INT
           MOVE ',"max_subagent_requests":' TO R-LIT
           PERFORM R-OUT-LIT
           MOVE R-R-LIM-SUBREQ TO R-VAL
           PERFORM R-OUT-INT
           MOVE ',"max_searches":' TO R-LIT
           PERFORM R-OUT-LIT
           MOVE R-R-LIM-SEARCH TO R-VAL
           PERFORM R-OUT-INT
           MOVE ',"max_subagent_concurrency":' TO R-LIT
           PERFORM R-OUT-LIT
           MOVE R-R-LIM-CONC TO R-VAL
           PERFORM R-OUT-INT
           MOVE '},"stop":{"warn_usd":' TO R-LIT
           PERFORM R-OUT-LIT
           MOVE R-R-STOP-WARN(1:R-R-STOP-WARN-LEN)
             TO R-STR(1:R-R-STOP-WARN-LEN)
           MOVE R-R-STOP-WARN-LEN TO R-STRLEN
           PERFORM R-OUT-STR
           MOVE ',"stop_usd":' TO R-LIT
           PERFORM R-OUT-LIT
           MOVE R-R-STOP-USD(1:R-R-STOP-USD-LEN)
             TO R-STR(1:R-R-STOP-USD-LEN)
           MOVE R-R-STOP-USD-LEN TO R-STRLEN
           PERFORM R-OUT-STR
           MOVE '},"subagents":' TO R-LIT
           PERFORM R-OUT-LIT
           IF R-R-SUB-PRESENT = 1
              MOVE R-R-SUB-COUNT TO R-ARR-COUNT
              MOVE R-R-SUB-TABLE TO R-ARR
              PERFORM R-OUT-ARR
           ELSE
              MOVE "null" TO R-LIT
              PERFORM R-OUT-LIT
           END-IF
           MOVE ',"can_start_subagents":' TO R-LIT
           PERFORM R-OUT-LIT
           MOVE R-R-CAN-SUB TO R-BOOL
           PERFORM R-OUT-BOOL
           MOVE ',"origin":' TO R-LIT
           PERFORM R-OUT-LIT
           MOVE R-R-ORIGIN(1:R-R-ORIGINLEN)
             TO R-STR(1:R-R-ORIGINLEN)
           MOVE R-R-ORIGINLEN TO R-STRLEN
           PERFORM R-OUT-STR
           MOVE "}" TO R-LIT
           PERFORM R-OUT-LIT.

       R-DO-LIST.
           MOVE 0 TO R-FAIL
           MOVE SPACES TO R-ERR
           MOVE "look" TO R-NAME
           MOVE 4 TO R-NAMELEN
           PERFORM R-DO-OPEN
           MOVE 0 TO R-EXCLUDED
           IF R-FAIL = 0 AND R-R-VIEW-PRESENT = 1
              PERFORM VARYING R-VI FROM 1 BY 1
                 UNTIL R-VI > R-R-VIEW-READ-COUNT OR R-EXCLUDED = 1
                 IF R-RVR-LEN(R-VI) = 1 AND
                    R-RVR-TEXT(R-VI)(1:1) = "."
                    MOVE R-HERE(1:R-HERELEN) TO R-EX-PATH(1:R-HERELEN)
                    MOVE R-HERELEN TO R-EX-PATHLEN
                 ELSE
                    MOVE R-RVR-TEXT(R-VI)(1:R-RVR-LEN(R-VI))
                      TO R-EX-PATH(1:R-RVR-LEN(R-VI))
                    MOVE R-RVR-LEN(R-VI) TO R-EX-PATHLEN
                 END-IF
                 PERFORM R-IS-EXCLUDED
              END-PERFORM
           END-IF
           MOVE "look" TO R-DEFAULT-ROLE
           IF R-EXCLUDED = 1
              MOVE "talk" TO R-NAME
              MOVE 4 TO R-NAMELEN
              PERFORM R-DO-OPEN
              IF R-FAIL = 0 AND R-R-VIEW-PRESENT = 0
                 MOVE "talk" TO R-DEFAULT-ROLE
              END-IF
           END-IF
           MOVE 0 TO R-FAIL
           MOVE SPACES TO R-ERR
           PERFORM R-LIST-USER-NAMES
           PERFORM R-PROJECT-ROLES
           PERFORM R-LIST-PROJECT-NAMES
           PERFORM R-LIST-ALL-NAMES
           PERFORM R-LIST-CAND-NAMES.

       R-LIST-USER-NAMES.
           MOVE 0 TO R-TMP-COUNT
           MOVE R-CONFIG(1:R-CONFIGLEN) TO R-JB(1:R-CONFIGLEN)
           MOVE R-CONFIGLEN TO R-JBLEN
           MOVE "roles" TO R-JS
           MOVE 5 TO R-JSLEN
           PERFORM R-JOIN-PATH
           MOVE R-JOIN(1:R-JOINLEN) TO R-FOLDER(1:R-JOINLEN)
           MOVE R-JOINLEN TO R-FOLDERLEN
           PERFORM R-LIST-NAMES-IN-FOLDER
           PERFORM R-SORT-TMP-NAMES
           PERFORM R-DEDUP-TMP-NAMES
           MOVE R-TMP-COUNT TO R-USER-COUNT
           MOVE R-TMP-NAMES TO R-USER-NAMES.

       R-LIST-PROJECT-NAMES.
           MOVE 0 TO R-PROJ-COUNT R-TMP-COUNT
           IF R-PROJ-FOUND = 1
              MOVE R-PROJ-ROLES(1:R-PROJ-ROLEN)
                TO R-FOLDER(1:R-PROJ-ROLEN)
              MOVE R-PROJ-ROLEN TO R-FOLDERLEN
              PERFORM R-LIST-NAMES-IN-FOLDER
              PERFORM R-SORT-TMP-NAMES
              PERFORM R-DEDUP-TMP-NAMES
              MOVE R-TMP-COUNT TO R-PROJ-COUNT
              MOVE R-TMP-NAMES TO R-PROJ-NAMES
           END-IF.

       R-LIST-NAMES-IN-FOLDER.
           CALL "sp_list_dir" USING R-FOLDER R-FOLDERLEN R-DIRBUF
             R-DIRBUFMAX R-DIRBUFLEN R-DIRCOUNT RETURNING R-RC
           IF R-RC = 0
              MOVE 1 TO R-DIROFF
              PERFORM UNTIL R-DIROFF > R-DIRBUFLEN
                 MOVE R-DIRBUF(R-DIROFF:1) TO R-ENTRY-TYPE
                 ADD 1 TO R-DIROFF
                 MOVE 0 TO R-ENAMELEN
                 MOVE SPACES TO R-ENAME
                 PERFORM UNTIL R-DIROFF > R-DIRBUFLEN OR
                    R-DIRBUF(R-DIROFF:1) = X"00"
                    IF R-ENAMELEN < 1024
                       ADD 1 TO R-ENAMELEN
                       MOVE R-DIRBUF(R-DIROFF:1)
                         TO R-ENAME(R-ENAMELEN:1)
                    END-IF
                    ADD 1 TO R-DIROFF
                 END-PERFORM
                 IF R-DIROFF <= R-DIRBUFLEN
                    ADD 1 TO R-DIROFF
                 END-IF
                 PERFORM R-ENTRY-STEM
                 IF R-HAS-EXT = 1
                    IF R-TMP-COUNT < 512
                       ADD 1 TO R-TMP-COUNT
                       MOVE R-STRLEN TO R-TN-LEN(R-TMP-COUNT)
                       IF R-STRLEN > 0
                          MOVE R-STR(1:R-STRLEN) TO
                            R-TN-TEXT(R-TMP-COUNT)(1:R-STRLEN)
                       END-IF
                    END-IF
                 END-IF
              END-PERFORM
           END-IF.

       R-ENTRY-STEM.
           MOVE 0 TO R-HAS-EXT R-DOTPOS
           PERFORM VARYING R-I FROM R-ENAMELEN BY -1
              UNTIL R-I < 1 OR R-DOTPOS > 0
              IF R-ENAME(R-I:1) = "."
                 MOVE R-I TO R-DOTPOS
              END-IF
           END-PERFORM
           IF R-DOTPOS > 1
              COMPUTE R-EXTLEN = R-ENAMELEN - R-DOTPOS
              IF R-EXTLEN = 4 OR R-EXTLEN = 2
                 MOVE R-ENAME(R-DOTPOS + 1:R-EXTLEN) TO R-EXT
                 IF (R-EXTLEN = 4 AND R-EXT(1:4) = "json") OR
                    (R-EXTLEN = 2 AND R-EXT(1:2) = "md")
                    MOVE 1 TO R-HAS-EXT
                    COMPUTE R-STEMLEN = R-DOTPOS - 1
                    MOVE SPACES TO R-STR
                    IF R-STEMLEN > 0
                       MOVE R-ENAME(1:R-STEMLEN)
                         TO R-STR(1:R-STEMLEN)
                    END-IF
                    MOVE R-STEMLEN TO R-STRLEN
                 END-IF
              END-IF
           END-IF.

       R-SORT-TMP-NAMES.
           IF R-TMP-COUNT > 1
              PERFORM VARYING R-I FROM 2 BY 1
                 UNTIL R-I > R-TMP-COUNT
                 MOVE R-TN-TEXT(R-I) TO R-TMP-PATH
                 MOVE R-TN-LEN(R-I) TO R-TMP-PATHLEN
                 MOVE R-I TO R-J
                 MOVE 0 TO R-SORT-STOP
                 PERFORM UNTIL R-J <= 1 OR R-SORT-STOP = 1
                    COMPUTE R-K = R-J - 1
                    MOVE R-TN-TEXT(R-K) TO R-PA
                    MOVE R-TN-LEN(R-K) TO R-PALEN
                    MOVE R-TMP-PATH(1:R-TMP-PATHLEN) TO R-PB
                    MOVE R-TMP-PATHLEN TO R-PBLEN
                    PERFORM R-STR-CMP
                    IF R-CMP-RES <= 0
                       MOVE 1 TO R-SORT-STOP
                    ELSE
                       MOVE R-TN-TEXT(R-K) TO R-TN-TEXT(R-J)
                       MOVE R-TN-LEN(R-K) TO R-TN-LEN(R-J)
                       SUBTRACT 1 FROM R-J
                    END-IF
                 END-PERFORM
                 MOVE R-TMP-PATH(1:R-TMP-PATHLEN)
                   TO R-TN-TEXT(R-J)
                 MOVE R-TMP-PATHLEN TO R-TN-LEN(R-J)
              END-PERFORM
           END-IF.

       R-DEDUP-TMP-NAMES.
           MOVE 0 TO R-W
           PERFORM VARYING R-I FROM 1 BY 1 UNTIL R-I > R-TMP-COUNT
              MOVE 0 TO R-FOUND-ANY
              IF R-W > 0
                 IF R-TN-LEN(R-W) = R-TN-LEN(R-I)
                    IF R-TN-TEXT(R-W)(1:R-TN-LEN(R-W)) =
                       R-TN-TEXT(R-I)(1:R-TN-LEN(R-I))
                       MOVE 1 TO R-FOUND-ANY
                    END-IF
                 END-IF
              END-IF
              IF R-FOUND-ANY = 0
                 ADD 1 TO R-W
                 IF R-W NOT = R-I
                    MOVE R-TN-TEXT(R-I) TO R-TN-TEXT(R-W)
                    MOVE R-TN-LEN(R-I) TO R-TN-LEN(R-W)
                 END-IF
              END-IF
           END-PERFORM
           MOVE R-W TO R-TMP-COUNT.

       R-STR-CMP.
           MOVE 0 TO R-CMP-RES
           MOVE 1 TO R-CMPI
           PERFORM UNTIL R-CMPI > R-PALEN OR R-CMPI > R-PBLEN OR
              R-CMP-RES NOT = 0
              MOVE R-PA(R-CMPI:1) TO R-CH
              MOVE R-PB(R-CMPI:1) TO R-CH2
              MOVE FUNCTION ORD(R-CH) TO R-ORD
              MOVE FUNCTION ORD(R-CH2) TO R-ORD2
              IF R-ORD < R-ORD2
                 MOVE -1 TO R-CMP-RES
              ELSE
                 IF R-ORD > R-ORD2
                    MOVE 1 TO R-CMP-RES
                 END-IF
              END-IF
              ADD 1 TO R-CMPI
           END-PERFORM
           IF R-CMP-RES = 0
              IF R-PALEN < R-PBLEN
                 MOVE -1 TO R-CMP-RES
              ELSE
                 IF R-PALEN > R-PBLEN
                    MOVE 1 TO R-CMP-RES
                 END-IF
              END-IF
           END-IF.

       R-NAME-IN-TABLE.
           MOVE 0 TO R-FOUND-ANY
           PERFORM VARYING R-K FROM 1 BY 1
              UNTIL R-K > R-TMP-COUNT2 OR R-FOUND-ANY = 1
              IF R-TN-LEN(R-K) = R-CN-NAMELEN
                 IF R-TN-TEXT(R-K)(1:R-TN-LEN(R-K)) =
                    R-NAME(1:R-NAMELEN)
                    MOVE 1 TO R-FOUND-ANY
                 END-IF
              END-IF
           END-PERFORM.

       R-LIST-ALL-NAMES.
           MOVE R-USER-COUNT TO R-ALL-COUNT
           MOVE R-USER-NAMES TO R-ALL-NAMES
           PERFORM VARYING R-I FROM 1 BY 1 UNTIL R-I > R-PROJ-COUNT
              IF NOT ((R-PN-LEN(R-I) = 4 AND
                 R-PN-TEXT(R-I)(1:4) = "look") OR
                 (R-PN-LEN(R-I) = 4 AND
                 R-PN-TEXT(R-I)(1:4) = "talk"))
                 MOVE R-PN-TEXT(R-I)(1:R-PN-LEN(R-I))
                   TO R-CN-NAME(1:R-PN-LEN(R-I))
                 MOVE R-PN-LEN(R-I) TO R-CN-NAMELEN
                 MOVE "role" TO R-CN-WHAT
                 MOVE 4 TO R-CN-WHATLEN
                 PERFORM R-DO-CHECK-NAME
                 IF R-CN-OK = 1
                    MOVE 0 TO R-FOUND-ANY
                    PERFORM VARYING R-J FROM 1 BY 1
                       UNTIL R-J > R-ALL-COUNT OR R-FOUND-ANY = 1
                       IF R-AN-LEN(R-J) = R-PN-LEN(R-I)
                          IF R-AN-TEXT(R-J)(1:R-AN-LEN(R-J)) =
                             R-PN-TEXT(R-I)(1:R-PN-LEN(R-I))
                             MOVE 1 TO R-FOUND-ANY
                          END-IF
                       END-IF
                    END-PERFORM
                    IF R-FOUND-ANY = 0 AND R-ALL-COUNT < 256
                       ADD 1 TO R-ALL-COUNT
                       MOVE R-PN-TEXT(R-I)
                         TO R-AN-TEXT(R-ALL-COUNT)
                       MOVE R-PN-LEN(R-I)
                         TO R-AN-LEN(R-ALL-COUNT)
                    END-IF
                 END-IF
              END-IF
           END-PERFORM
           MOVE 0 TO R-LOOK-JSON-EXISTS
           MOVE R-CONFIG(1:R-CONFIGLEN) TO R-JB(1:R-CONFIGLEN)
           MOVE R-CONFIGLEN TO R-JBLEN
           MOVE "roles/look.json" TO R-JS
           MOVE 15 TO R-JSLEN
           PERFORM R-JOIN-PATH
           MOVE R-JOIN(1:R-JOINLEN) TO R-PATH(1:R-JOINLEN)
           MOVE R-JOINLEN TO R-PATHLEN
           CALL "sp_file_exists" USING R-PATH R-PATHLEN R-EXISTS
             RETURNING R-RC
           IF R-EXISTS = 1
              PERFORM VARYING R-I FROM 1 BY 1 UNTIL R-I > 8
                 MOVE SPACES TO R-CN-NAME
                 MOVE R-BN(R-I) TO R-CN-NAME
                 MOVE 0 TO R-CN-NAMELEN
                 PERFORM VARYING R-J FROM 16 BY -1 UNTIL R-J < 1 OR
                    R-CN-NAME(R-J:1) NOT = SPACE
                    CONTINUE
                 END-PERFORM
                 MOVE R-J TO R-CN-NAMELEN
                 MOVE 0 TO R-FOUND-ANY
                 PERFORM VARYING R-J FROM 1 BY 1
                    UNTIL R-J > R-ALL-COUNT OR R-FOUND-ANY = 1
                    IF R-AN-LEN(R-J) = R-CN-NAMELEN
                       IF R-AN-TEXT(R-J)(1:R-AN-LEN(R-J)) =
                          R-CN-NAME(1:R-CN-NAMELEN)
                          MOVE 1 TO R-FOUND-ANY
                       END-IF
                    END-IF
                 END-PERFORM
                 IF R-FOUND-ANY = 0 AND R-ALL-COUNT < 256
                    ADD 1 TO R-ALL-COUNT
                    MOVE R-CN-NAME(1:R-CN-NAMELEN)
                      TO R-AN-TEXT(R-ALL-COUNT)
                    MOVE R-CN-NAMELEN
                      TO R-AN-LEN(R-ALL-COUNT)
                 END-IF
              END-PERFORM
           END-IF.

       R-LIST-CAND-NAMES.
           MOVE 0 TO R-TMP-COUNT
           PERFORM VARYING R-I FROM 1 BY 1 UNTIL R-I > R-USER-COUNT
              IF R-TMP-COUNT < 512
                 ADD 1 TO R-TMP-COUNT
                 MOVE R-UN-TEXT(R-I) TO R-TN-TEXT(R-TMP-COUNT)
                 MOVE R-UN-LEN(R-I) TO R-TN-LEN(R-TMP-COUNT)
              END-IF
           END-PERFORM
           PERFORM VARYING R-I FROM 1 BY 1 UNTIL R-I > R-ALL-COUNT
              IF R-TMP-COUNT < 512
                 ADD 1 TO R-TMP-COUNT
                 MOVE R-AN-TEXT(R-I) TO R-TN-TEXT(R-TMP-COUNT)
                 MOVE R-AN-LEN(R-I) TO R-TN-LEN(R-TMP-COUNT)
              END-IF
           END-PERFORM
           IF R-TMP-COUNT < 510
              ADD 1 TO R-TMP-COUNT
              MOVE "look" TO R-TN-TEXT(R-TMP-COUNT)
              MOVE 4 TO R-TN-LEN(R-TMP-COUNT)
              ADD 1 TO R-TMP-COUNT
              MOVE "talk" TO R-TN-TEXT(R-TMP-COUNT)
              MOVE 4 TO R-TN-LEN(R-TMP-COUNT)
           END-IF
           PERFORM R-SORT-TMP-NAMES
           PERFORM R-DEDUP-TMP-NAMES
           MOVE R-TMP-COUNT TO R-CAND-COUNT
           MOVE R-TMP-NAMES TO R-CAND-NAMES.

       R-IS-EXCLUDED.
           MOVE 0 TO R-EXCLUDED
           CALL "sp_realpath" USING R-EX-PATH R-EX-PATHLEN R-EX-REAL
             4096 R-EX-REALLEN RETURNING R-RC
           IF R-RC = 0
              CALL "sp_get_home" USING R-HOME-OWN 4096 R-HOME-OWNLEN
                R-USER 256 R-USERLEN RETURNING R-RC
              IF R-RC = 0
                 MOVE SPACES TO R-HOME-ENV
                 ACCEPT R-HOME-ENV FROM ENVIRONMENT "HOME"
                 MOVE 0 TO R-HOME-ENVLEN
                 PERFORM VARYING R-I FROM 4096 BY -1 UNTIL R-I < 1 OR
                    R-HOME-ENV(R-I:1) NOT = SPACE
                    CONTINUE
                 END-PERFORM
                 MOVE R-I TO R-HOME-ENVLEN
                 IF R-HOME-ENVLEN = 0
                    MOVE R-HOME-OWN(1:R-HOME-OWNLEN)
                      TO R-HOME-ENV(1:R-HOME-OWNLEN)
                    MOVE R-HOME-OWNLEN TO R-HOME-ENVLEN
                 END-IF
                 PERFORM R-VALIDATE-HOMES
                 IF R-FAIL = 0
                    PERFORM R-OWN-PLACES
                    IF R-FAIL = 0
                       PERFORM VARYING R-I FROM 1 BY 1 UNTIL R-I > 2 OR
                          R-EXCLUDED = 1
                          MOVE R-EX-REAL(1:R-EX-REALLEN) TO R-PA
                          MOVE R-EX-REALLEN TO R-PALEN
                          MOVE R-HM-PATH(R-I) TO R-PB
                          MOVE R-HM-LEN(R-I) TO R-PBLEN
                          PERFORM R-PATH-PREFIX
                          IF R-PREFIX-FLAG = 1
                             MOVE 1 TO R-EXCLUDED
                          END-IF
                       END-PERFORM
                       PERFORM VARYING R-I FROM 1 BY 1 UNTIL R-I > 4 OR
                          R-EXCLUDED = 1
                          MOVE R-OP-PATH(R-I) TO R-PA
                          MOVE R-OP-LEN(R-I) TO R-PALEN
                          MOVE R-EX-REAL(1:R-EX-REALLEN) TO R-PB
                          MOVE R-EX-REALLEN TO R-PBLEN
                          PERFORM R-PATH-PREFIX
                          IF R-PREFIX-FLAG = 1
                             MOVE 1 TO R-EXCLUDED
                          END-IF
                       END-PERFORM
                    END-IF
                 END-IF
              END-IF
           END-IF.

       R-VALIDATE-HOMES.
           MOVE 0 TO R-FAIL
           MOVE R-HOME-OWN(1:R-HOME-OWNLEN) TO R-HM-PATH(1)
           MOVE R-HOME-OWNLEN TO R-HM-LEN(1)
           MOVE R-HOME-ENV(1:R-HOME-ENVLEN) TO R-HM-PATH(2)
           MOVE R-HOME-ENVLEN TO R-HM-LEN(2)
           PERFORM VARYING R-I FROM 1 BY 1 UNTIL R-I > 2 OR R-FAIL = 1
              MOVE R-HM-PATH(R-I)(1:R-HM-LEN(R-I))
                TO R-PATH(1:R-HM-LEN(R-I))
              MOVE R-HM-LEN(R-I) TO R-PATHLEN
              PERFORM R-CHECK-ABS-CLEAN
              IF R-FAIL = 0
                 CALL "sp_realpath" USING R-PATH R-PATHLEN R-REAL 4096
                   R-REALLEN RETURNING R-RC
                 IF R-RC = 0
                    MOVE R-REAL(1:R-REALLEN)
                      TO R-HM-PATH(R-I)(1:R-REALLEN)
                    MOVE R-REALLEN TO R-HM-LEN(R-I)
                 END-IF
              END-IF
           END-PERFORM.

       R-CHECK-ABS-CLEAN.
           IF R-PATHLEN < 1 OR R-PATH(1:1) NOT = "/"
              MOVE 1 TO R-FAIL
           END-IF
           IF R-FAIL = 0
              PERFORM VARYING R-J FROM 1 BY 1 UNTIL R-J > R-PATHLEN
                 MOVE R-PATH(R-J:1) TO R-CH
                 MOVE FUNCTION ORD(R-CH) TO R-ORD
                 SUBTRACT 1 FROM R-ORD
                 IF R-ORD < 32 OR R-ORD = 127
                    MOVE 1 TO R-FAIL
                 END-IF
              END-PERFORM
           END-IF
           IF R-FAIL = 0
              MOVE 1 TO R-J
              PERFORM UNTIL R-J > R-PATHLEN
                 IF R-PATH(R-J:1) = "/"
                    ADD 1 TO R-J
                 ELSE
                    MOVE R-J TO R-K
                    PERFORM UNTIL R-K > R-PATHLEN OR
                       R-PATH(R-K:1) = "/"
                       ADD 1 TO R-K
                    END-PERFORM
                    IF R-K - R-J = 2 AND
                       R-PATH(R-J:2) = ".."
                       MOVE 1 TO R-FAIL
                    END-IF
                    MOVE R-K TO R-J
                 END-IF
              END-PERFORM
           END-IF.

       R-OWN-PLACES.
           MOVE 0 TO R-FAIL
           MOVE 0 TO R-N
           PERFORM VARYING R-I FROM 1 BY 1 UNTIL R-I > 2 OR R-FAIL = 1
              MOVE R-HM-PATH(R-I)(1:R-HM-LEN(R-I))
                TO R-JB(1:R-HM-LEN(R-I))
              MOVE R-HM-LEN(R-I) TO R-JBLEN
              MOVE ".config/skein" TO R-JS
              MOVE 13 TO R-JSLEN
              PERFORM R-JOIN-PATH
              MOVE R-JOIN(1:R-JOINLEN) TO R-PATH(1:R-JOINLEN)
              MOVE R-JOINLEN TO R-PATHLEN
              PERFORM R-ADD-OWN-PLACE
              IF R-FAIL = 0
                 MOVE R-HM-PATH(R-I)(1:R-HM-LEN(R-I))
                   TO R-JB(1:R-HM-LEN(R-I))
                 MOVE R-HM-LEN(R-I) TO R-JBLEN
                 MOVE ".local/state/skein" TO R-JS
                 MOVE 19 TO R-JSLEN
                 PERFORM R-JOIN-PATH
                 MOVE R-JOIN(1:R-JOINLEN) TO R-PATH(1:R-JOINLEN)
                 MOVE R-JOINLEN TO R-PATHLEN
                 PERFORM R-ADD-OWN-PLACE
              END-IF
           END-PERFORM.

       R-ADD-OWN-PLACE.
           CALL "sp_realpath" USING R-PATH R-PATHLEN R-REAL 4096
             R-REALLEN RETURNING R-RC
           IF R-RC = 0
              MOVE R-REAL(1:R-REALLEN) TO R-PATH(1:R-REALLEN)
              MOVE R-REALLEN TO R-PATHLEN
           END-IF
           PERFORM R-CHECK-ABS-CLEAN
           IF R-FAIL = 0
              ADD 1 TO R-N
              MOVE R-PATH(1:R-PATHLEN)
                TO R-OP-PATH(R-N)(1:R-PATHLEN)
              MOVE R-PATHLEN TO R-OP-LEN(R-N)
           END-IF.

       R-PATH-PREFIX.
           MOVE 0 TO R-PREFIX-FLAG
           IF R-PALEN = 0 OR R-PBLEN < R-PALEN
              CONTINUE
           ELSE
              IF R-PB(1:R-PALEN) = R-PA(1:R-PALEN)
                 IF R-PBLEN = R-PALEN
                    MOVE 1 TO R-PREFIX-FLAG
                 ELSE
                    IF R-PA(R-PALEN:1) = "/"
                       MOVE 1 TO R-PREFIX-FLAG
                    ELSE
                       IF R-PB(R-PALEN + 1:1) = "/"
                          MOVE 1 TO R-PREFIX-FLAG
                       END-IF
                    END-IF
                 END-IF
              END-IF
           END-IF.

       R-BUILD-LIST-JSON.
           PERFORM R-OUT-RESET
           MOVE '{"user_roles":' TO R-LIT
           PERFORM R-OUT-LIT
           MOVE R-USER-COUNT TO R-ARR-COUNT
           MOVE R-USER-NAMES TO R-ARR
           PERFORM R-OUT-ARR
           MOVE ',"all":' TO R-LIT
           PERFORM R-OUT-LIT
           MOVE R-ALL-COUNT TO R-ARR-COUNT
           MOVE R-ALL-NAMES TO R-ARR
           PERFORM R-OUT-ARR
           MOVE ',"precedence_layers":{' TO R-LIT
           PERFORM R-OUT-LIT
           PERFORM VARYING R-I FROM 1 BY 1 UNTIL R-I > R-CAND-COUNT
              IF R-I > 1
                 MOVE "," TO R-LIT
                 PERFORM R-OUT-LIT
              END-IF
              MOVE R-CN-TEXT(R-I)(1:R-CN-LEN(R-I))
                TO R-STR(1:R-CN-LEN(R-I))
              MOVE R-CN-LEN(R-I) TO R-STRLEN
              PERFORM R-OUT-STR
              MOVE ":" TO R-LIT
              PERFORM R-OUT-LIT
              MOVE R-CN-TEXT(R-I)(1:R-CN-LEN(R-I))
                TO R-NAME(1:R-CN-LEN(R-I))
              MOVE R-CN-LEN(R-I) TO R-NAMELEN
              PERFORM R-OUT-LAYERS
           END-PERFORM
           MOVE '},"default_role":' TO R-LIT
           PERFORM R-OUT-LIT
           MOVE SPACES TO R-STR
           IF R-DEFAULT-ROLE = "talk"
              MOVE "talk" TO R-STR
              MOVE 4 TO R-STRLEN
           ELSE
              MOVE "look" TO R-STR
              MOVE 4 TO R-STRLEN
           END-IF
           PERFORM R-OUT-STR
           MOVE "}" TO R-LIT
           PERFORM R-OUT-LIT.

       R-OUT-LAYERS.
           MOVE R-NAME(1:R-NAMELEN) TO R-CN-NAME(1:R-NAMELEN)
           MOVE R-NAMELEN TO R-CN-NAMELEN
           MOVE "role" TO R-CN-WHAT
           MOVE 4 TO R-CN-WHATLEN
           PERFORM R-DO-CHECK-NAME
           IF R-CN-OK = 0
              MOVE "[" TO R-LIT
              PERFORM R-OUT-LIT
              MOVE "]" TO R-LIT
              PERFORM R-OUT-LIT
           ELSE
              MOVE "[" TO R-LIT
              PERFORM R-OUT-LIT
              MOVE 0 TO R-COMMA R-HAS-ACTIVE
              PERFORM R-OUT-LAYER-USER
              PERFORM R-OUT-LAYER-PROJECT
              PERFORM R-OUT-LAYER-BUILTIN
              MOVE "]" TO R-LIT
              PERFORM R-OUT-LIT
           END-IF.

       R-OUT-LAYER-USER.
           MOVE 0 TO R-PATH-ARR-COUNT
           MOVE R-CONFIG(1:R-CONFIGLEN) TO R-JB(1:R-CONFIGLEN)
           MOVE R-CONFIGLEN TO R-JBLEN
           MOVE "roles" TO R-JS
           MOVE 5 TO R-JSLEN
           PERFORM R-JOIN-PATH
           MOVE R-JOIN(1:R-JOINLEN) TO R-FOLDER(1:R-JOINLEN)
           MOVE R-JOINLEN TO R-FOLDERLEN
           PERFORM R-COLLECT-LAYER-FILES
           IF R-PATH-ARR-COUNT > 0
              IF R-COMMA = 1
                 MOVE "," TO R-LIT
                 PERFORM R-OUT-LIT
              END-IF
              MOVE 1 TO R-COMMA R-HAS-ACTIVE
              MOVE '{"from":"user","active":true,"files":'
                TO R-LIT
              PERFORM R-OUT-LIT
              PERFORM R-OUT-PATH-ARR
              MOVE ',"note":null}' TO R-LIT
              PERFORM R-OUT-LIT
           END-IF.

       R-OUT-LAYER-PROJECT.
           IF R-PROJ-FOUND = 1
              MOVE 0 TO R-PATH-ARR-COUNT
              MOVE R-PROJ-ROLES(1:R-PROJ-ROLEN)
                TO R-FOLDER(1:R-PROJ-ROLEN)
              MOVE R-PROJ-ROLEN TO R-FOLDERLEN
              PERFORM R-COLLECT-LAYER-FILES
              IF R-PATH-ARR-COUNT > 0
                 MOVE 0 TO R-LAYER-BLOCKED
                 IF (R-NAMELEN = 4 AND R-NAME(1:4) = "look") OR
                    (R-NAMELEN = 4 AND R-NAME(1:4) = "talk")
                    MOVE 1 TO R-LAYER-BLOCKED
                 END-IF
                 MOVE 0 TO R-LAYER-ACTIVE
                 IF R-HAS-ACTIVE = 0 AND R-LAYER-BLOCKED = 0
                    MOVE 1 TO R-LAYER-ACTIVE
                 END-IF
                 MOVE 0 TO R-LAYER-NOTE-PRESENT
                 IF R-LAYER-BLOCKED = 1
                    MOVE 1 TO R-LAYER-NOTE-PRESENT
                    MOVE "ignored: projects cannot override default"
                      TO R-LAYER-NOTE
           STRING
           R-LAYER-NOTE(1:41) DELIMITED BY SIZE
           " roles look and talk" DELIMITED BY SIZE
           INTO R-LAYER-NOTE
           END-STRING
                    MOVE 61 TO R-LAYER-NOTE-LEN
                 ELSE
                    IF R-HAS-ACTIVE = 1
                       MOVE 1 TO R-LAYER-NOTE-PRESENT
                       MOVE "shadowed by your role" TO R-LAYER-NOTE
                       MOVE 21 TO R-LAYER-NOTE-LEN
                    END-IF
                 END-IF
                 IF R-LAYER-ACTIVE = 1
                    MOVE 1 TO R-HAS-ACTIVE
                 END-IF
                 IF R-COMMA = 1
                    MOVE "," TO R-LIT
                    PERFORM R-OUT-LIT
                 END-IF
                 MOVE 1 TO R-COMMA
                 MOVE '{"from":"project","active":' TO R-LIT
                 PERFORM R-OUT-LIT
                 MOVE R-LAYER-ACTIVE TO R-BOOL
                 PERFORM R-OUT-BOOL
                 MOVE ',"files":' TO R-LIT
                 PERFORM R-OUT-LIT
                 PERFORM R-OUT-PATH-ARR
                 MOVE ',"note":' TO R-LIT
                 PERFORM R-OUT-LIT
                 IF R-LAYER-NOTE-PRESENT = 1
                    MOVE R-LAYER-NOTE(1:R-LAYER-NOTE-LEN)
                      TO R-STR(1:R-LAYER-NOTE-LEN)
                    MOVE R-LAYER-NOTE-LEN TO R-STRLEN
                    PERFORM R-OUT-STR
                 ELSE
                    MOVE "null" TO R-LIT
                    PERFORM R-OUT-LIT
                 END-IF
                 MOVE "}" TO R-LIT
                 PERFORM R-OUT-LIT
              END-IF
           END-IF.

       R-OUT-LAYER-BUILTIN.
           MOVE R-NAME(1:R-NAMELEN) TO R-CN-NAME(1:R-NAMELEN)
           MOVE R-NAMELEN TO R-CN-NAMELEN
           MOVE "role" TO R-CN-WHAT
           MOVE 4 TO R-CN-WHATLEN
           MOVE 0 TO R-ISBUILTIN
           EVALUATE TRUE
              WHEN R-NAMELEN = 5 AND R-NAME(1:5) = "audit"
                 MOVE 1 TO R-ISBUILTIN
              WHEN R-NAMELEN = 5 AND R-NAME(1:5) = "debug"
                 MOVE 1 TO R-ISBUILTIN
              WHEN R-NAMELEN = 7 AND R-NAME(1:7) = "explore"
                 MOVE 1 TO R-ISBUILTIN
              WHEN R-NAMELEN = 4 AND R-NAME(1:4) = "plan"
                 MOVE 1 TO R-ISBUILTIN
              WHEN R-NAMELEN = 8 AND R-NAME(1:8) = "research"
                 MOVE 1 TO R-ISBUILTIN
              WHEN R-NAMELEN = 6 AND R-NAME(1:6) = "review"
                 MOVE 1 TO R-ISBUILTIN
              WHEN R-NAMELEN = 4 AND R-NAME(1:4) = "talk"
                 MOVE 1 TO R-ISBUILTIN
              WHEN R-NAMELEN = 4 AND R-NAME(1:4) = "test"
                 MOVE 1 TO R-ISBUILTIN
           END-EVALUATE
           MOVE R-CONFIG(1:R-CONFIGLEN) TO R-JB(1:R-CONFIGLEN)
           MOVE R-CONFIGLEN TO R-JBLEN
           MOVE "roles/look.json" TO R-JS
           MOVE 15 TO R-JSLEN
           PERFORM R-JOIN-PATH
           MOVE R-JOIN(1:R-JOINLEN) TO R-PATH(1:R-JOINLEN)
           MOVE R-JOINLEN TO R-PATHLEN
           CALL "sp_file_exists" USING R-PATH R-PATHLEN R-EXISTS
             RETURNING R-RC
           IF R-ISBUILTIN = 1 AND R-EXISTS = 1
              MOVE 0 TO R-LAYER-ACTIVE
              IF R-HAS-ACTIVE = 0
                 MOVE 1 TO R-LAYER-ACTIVE
              END-IF
              MOVE 0 TO R-LAYER-NOTE-PRESENT
              IF R-HAS-ACTIVE = 1
                 MOVE 1 TO R-LAYER-NOTE-PRESENT
                 MOVE "shadowed by higher-precedence role"
                   TO R-LAYER-NOTE
                 MOVE 34 TO R-LAYER-NOTE-LEN
              END-IF
              IF R-COMMA = 1
                 MOVE "," TO R-LIT
                 PERFORM R-OUT-LIT
              END-IF
              MOVE 1 TO R-COMMA
              MOVE '{"from":"skein","active":' TO R-LIT
              PERFORM R-OUT-LIT
              MOVE R-LAYER-ACTIVE TO R-BOOL
              PERFORM R-OUT-BOOL
              MOVE ',"files":[],"note":' TO R-LIT
              PERFORM R-OUT-LIT
              IF R-LAYER-NOTE-PRESENT = 1
                 MOVE R-LAYER-NOTE(1:R-LAYER-NOTE-LEN)
                   TO R-STR(1:R-LAYER-NOTE-LEN)
                 MOVE R-LAYER-NOTE-LEN TO R-STRLEN
                 PERFORM R-OUT-STR
              ELSE
                 MOVE "null" TO R-LIT
                 PERFORM R-OUT-LIT
              END-IF
              MOVE "}" TO R-LIT
              PERFORM R-OUT-LIT
           END-IF.

       R-COLLECT-LAYER-FILES.
           MOVE 0 TO R-PATH-ARR-COUNT
           MOVE R-FOLDER(1:R-FOLDERLEN) TO R-JB(1:R-FOLDERLEN)
           MOVE R-FOLDERLEN TO R-JBLEN
           MOVE R-NAME(1:R-NAMELEN) TO R-JS(1:R-NAMELEN)
           MOVE R-NAMELEN TO R-JSLEN
           MOVE ".json" TO R-JS(R-JSLEN + 1:5)
           ADD 5 TO R-JSLEN
           PERFORM R-JOIN-PATH
           MOVE R-JOIN(1:R-JOINLEN) TO R-PATH(1:R-JOINLEN)
           MOVE R-JOINLEN TO R-PATHLEN
           CALL "sp_lstat_exists" USING R-PATH R-PATHLEN R-EXISTS
           IF R-EXISTS = 1
              ADD 1 TO R-PATH-ARR-COUNT
              MOVE R-PATH(1:R-PATHLEN) TO
                R-PAE-TEXT(R-PATH-ARR-COUNT)(1:R-PATHLEN)
              MOVE R-PATHLEN TO R-PAE-LEN(R-PATH-ARR-COUNT)
           END-IF
           MOVE R-FOLDER(1:R-FOLDERLEN) TO R-JB(1:R-FOLDERLEN)
           MOVE R-FOLDERLEN TO R-JBLEN
           MOVE R-NAME(1:R-NAMELEN) TO R-JS(1:R-NAMELEN)
           MOVE R-NAMELEN TO R-JSLEN
           MOVE ".md" TO R-JS(R-JSLEN + 1:3)
           ADD 3 TO R-JSLEN
           PERFORM R-JOIN-PATH
           MOVE R-JOIN(1:R-JOINLEN) TO R-PATH(1:R-JOINLEN)
           MOVE R-JOINLEN TO R-PATHLEN
           CALL "sp_lstat_exists" USING R-PATH R-PATHLEN R-EXISTS
           IF R-EXISTS = 1
              ADD 1 TO R-PATH-ARR-COUNT
              MOVE R-PATH(1:R-PATHLEN) TO
                R-PAE-TEXT(R-PATH-ARR-COUNT)(1:R-PATHLEN)
              MOVE R-PATHLEN TO R-PAE-LEN(R-PATH-ARR-COUNT)
           END-IF.
       END PROGRAM ROLE.
