       IDENTIFICATION DIVISION.
       PROGRAM-ID. ROLE-SETTINGS-PROGRAM.
      * Lead-side role settings assembly (role::settings equivalent).
      * Calls ROLE-OPEN for the role and CONFIG-ROUTE-PARSE-EFFORT for
      * routes. Supports local and metered routes with local file views;
      * unsupported online, MCP, custom-tool, clarify, and subscription
      * features fail closed with not_ported errors.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 RS-MAX-JSON PIC S9(9) COMP-5 VALUE 4194304.
       01 RS-MAX-STR PIC S9(9) COMP-5 VALUE 1048576.
       01 RS-MAX-SYS PIC S9(9) COMP-5 VALUE 131200.
       01 RS-MAX-ABOUT PIC S9(9) COMP-5 VALUE 65536.
       01 RS-MAX-PATH PIC S9(9) COMP-5 VALUE 4096.
       01 RS-MAX-LIST PIC S9(9) COMP-5 VALUE 64.
       01 RS-MAX-VIEW PIC S9(9) COMP-5 VALUE 32.
       01 RS-MAX-KEYS PIC S9(9) COMP-5 VALUE 256.
       01 RS-ROLE-JSON PIC X(1048576).
       01 RS-ROLE-JSONLEN PIC S9(9) COMP-5.
       01 RS-ROLE-JSONMAX PIC S9(9) COMP-5 VALUE 1048576.
       01 RS-ROUTE-RAW PIC X(4194304).
       01 RS-ROUTE-RAWLEN PIC S9(9) COMP-5.
       01 RS-ROUTE-CANON PIC X(4194304).
       01 RS-ROUTE-CANONLEN PIC S9(9) COMP-5.
       01 RS-ROUTE-CANONMAX PIC S9(9) COMP-5 VALUE 4194304.
       01 RS-TMP-CANON PIC X(4194304).
       01 RS-TMP-CANONLEN PIC S9(9) COMP-5.
       01 RS-STR PIC X(1048576).
       01 RS-STRLEN PIC S9(9) COMP-5.
       01 RS-ESC PIC X(4194304).
       01 RS-ESCLEN PIC S9(9) COMP-5.
       01 RS-ESC-MAX PIC S9(9) COMP-5 VALUE 4194304.
       01 RS-OUT PIC X(4194304).
       01 RS-OUTLEN PIC S9(9) COMP-5.
       01 RS-OUTMAX PIC S9(9) COMP-5 VALUE 4194304.
       01 RS-LIT PIC X(8192).
       01 RS-LITLEN PIC S9(9) COMP-5.
       01 RS-ERR PIC X(512).
       01 RS-JERR PIC X(32).
       01 RS-JERRPOS PIC S9(9) COMP-5.
       01 RS-FAIL PIC S9(4) COMP-5.
       01 RS-RC PIC S9(9) COMP-5.
       01 RS-I PIC S9(9) COMP-5.
       01 RS-J PIC S9(9) COMP-5.
       01 RS-K PIC S9(9) COMP-5.
       01 RS-N PIC S9(9) COMP-5.
       01 RS-ROOT PIC S9(9) COMP-5.
       01 RS-CHILD PIC S9(9) COMP-5.
       01 RS-CHILD2 PIC S9(9) COMP-5.
       01 RS-ITEM PIC S9(9) COMP-5.
       01 RS-TYPE PIC S9(9) COMP-5.
       01 RS-CNT PIC S9(9) COMP-5.
       01 RS-OK PIC S9(9) COMP-5.
       01 RS-VAL PIC S9(18) COMP-5.
       01 RS-VAL2 PIC S9(18) COMP-5.
       01 RS-BOOL PIC S9(4) COMP-5.
       01 RS-OPT-STATE PIC S9(4) COMP-5.
       01 RS-KEY PIC X(256).
       01 RS-KEYLEN PIC S9(9) COMP-5.
       01 RS-KEY2 PIC X(256).
       01 RS-KEY2LEN PIC S9(9) COMP-5.
       01 RS-FMT-VAL PIC 9(18) COMP-5.
       01 RS-FMT-D PIC Z(17)9.
       01 RS-FMT-X PIC X(18).
       01 RS-FMT-S PIC X(32).
       01 RS-FMT-SLEN PIC S9(9) COMP-5.
       01 RS-CONFIG PIC X(4096).
       01 RS-CONFIGLEN PIC S9(9) COMP-5.
       01 RS-HERE PIC X(4096).
       01 RS-HERELEN PIC S9(9) COMP-5.
       01 RS-NAME PIC X(256).
       01 RS-NAMELEN PIC S9(9) COMP-5.
       01 RS-ROUTE-IN PIC X(256).
       01 RS-ROUTE-INLEN PIC S9(9) COMP-5.
       01 RS-ROUTE-NAME PIC X(256).
       01 RS-ROUTE-NAMELEN PIC S9(9) COMP-5.
       01 RS-PATH PIC X(4096).
       01 RS-PATHLEN PIC S9(9) COMP-5.
       01 RS-PATH2 PIC X(4096).
       01 RS-PATH2LEN PIC S9(9) COMP-5.
       01 RS-SHORT PIC X(4096).
       01 RS-SHORTLEN PIC S9(9) COMP-5.
       01 RS-HOME PIC X(4096).
       01 RS-HOMELEN PIC S9(9) COMP-5.
       01 RS-EXISTS PIC S9(9) COMP-5.
       01 RS-ISDIR PIC S9(9) COMP-5.
       01 RS-REAL PIC X(4096).
       01 RS-REALLEN PIC S9(9) COMP-5.
       01 RS-REALMAX PIC S9(9) COMP-5 VALUE 4096.

      * Lead role fields extracted from canonical ROLE-OPEN JSON.
       01 RS-FROM PIC X(16).
       01 RS-FROM-LEN PIC S9(9) COMP-5.
       01 RS-LIKE-PRESENT PIC S9(4) COMP-5.
       01 RS-LIKE-LEN PIC S9(9) COMP-5.
       01 RS-LIKE PIC X(256).
       01 RS-ABOUT-PRESENT PIC S9(4) COMP-5.
       01 RS-ABOUT-LEN PIC S9(9) COMP-5.
       01 RS-ABOUT PIC X(65536).
       01 RS-ROUTE-COUNT PIC S9(9) COMP-5.
       01 RS-ROUTES.
          05 RS-RT OCCURS 64.
             10 RS-RT-TEXT PIC X(256).
             10 RS-RT-LEN PIC S9(9) COMP-5.
       01 RS-PREF-PRESENT PIC S9(4) COMP-5.
       01 RS-PREF-LEN PIC S9(9) COMP-5.
       01 RS-PREF PIC X(256).
       01 RS-EFFORT-PRESENT PIC S9(4) COMP-5.
       01 RS-EFFORT-LEN PIC S9(9) COMP-5.
       01 RS-EFFORT PIC X(256).
       01 RS-SUB-PRESENT PIC S9(4) COMP-5.
       01 RS-SUB-COUNT PIC S9(9) COMP-5.
       01 RS-SUBS.
          05 RS-SB OCCURS 64.
             10 RS-SB-TEXT PIC X(256).
             10 RS-SB-LEN PIC S9(9) COMP-5.
       01 RS-DEL-COUNT PIC S9(9) COMP-5.
       01 RS-DELS.
          05 RS-DL OCCURS 64.
             10 RS-DL-TEXT PIC X(256).
             10 RS-DL-LEN PIC S9(9) COMP-5.
       01 RS-AUTO PIC S9(4) COMP-5.
       01 RS-DELEG-PRESENT PIC S9(4) COMP-5.
       01 RS-DELEG-LEN PIC S9(9) COMP-5.
       01 RS-DELEG PIC X(16).
       01 RS-ALLOW-COUNT PIC S9(9) COMP-5.
       01 RS-ALLOWS.
          05 RS-AL OCCURS 64.
             10 RS-AL-TEXT PIC X(256).
             10 RS-AL-LEN PIC S9(9) COMP-5.
       01 RS-WEB PIC S9(4) COMP-5.
       01 RS-SEARCH-PRESENT PIC S9(4) COMP-5.
       01 RS-SEARCH-LEN PIC S9(9) COMP-5.
       01 RS-SEARCH PIC X(256).
       01 RS-CLARIFY PIC S9(4) COMP-5.
       01 RS-MCP-COUNT PIC S9(9) COMP-5.
       01 RS-MCPS.
          05 RS-MC OCCURS 64.
             10 RS-MC-TEXT PIC X(256).
             10 RS-MC-LEN PIC S9(9) COMP-5.
       01 RS-TOOLS-COUNT PIC S9(9) COMP-5.
       01 RS-TOOLS.
          05 RS-TL OCCURS 64.
             10 RS-TL-TEXT PIC X(256).
             10 RS-TL-LEN PIC S9(9) COMP-5.
       01 RS-GUIDANCE PIC S9(4) COMP-5.
       01 RS-SYS-PRESENT PIC S9(4) COMP-5.
       01 RS-SYS-LEN PIC S9(9) COMP-5.
       01 RS-SYS PIC X(131200).
       01 RS-VIEW-PRESENT PIC S9(4) COMP-5.
       01 RS-VIEW-READ-COUNT PIC S9(9) COMP-5.
       01 RS-VIEW-READS.
          05 RS-VR OCCURS 32.
             10 RS-VR-TEXT PIC X(4096).
             10 RS-VR-LEN PIC S9(9) COMP-5.
       01 RS-VIEW-WRITE-COUNT PIC S9(9) COMP-5.
       01 RS-VIEW-WRITES.
          05 RS-VW OCCURS 32.
             10 RS-VW-TEXT PIC X(4096).
             10 RS-VW-LEN PIC S9(9) COMP-5.
       01 RS-VIEW-TIMEOUT PIC S9(18) COMP-5.
       01 RS-VIEW-MAXOUT PIC S9(18) COMP-5.
       01 RS-LIMITS-PRESENT PIC S9(4) COMP-5.
       01 RS-LIM-REQ PIC S9(18) COMP-5.
       01 RS-LIM-TOOL PIC S9(18) COMP-5.
       01 RS-LIM-WALL PIC S9(18) COMP-5.
       01 RS-LIM-SUBREQ PIC S9(18) COMP-5.
       01 RS-LIM-SEARCH PIC S9(18) COMP-5.
       01 RS-LIM-CONC PIC S9(18) COMP-5.
       01 RS-STOP-WARN PIC X(64).
       01 RS-STOP-WARNLEN PIC S9(9) COMP-5.
       01 RS-STOP-USD PIC X(64).
       01 RS-STOP-USDLEN PIC S9(9) COMP-5.
       01 RS-STOP-PRESENT PIC S9(4) COMP-5.

      * View keys gathered from route/search files.
       01 RS-KEY-COUNT PIC S9(9) COMP-5.
       01 RS-KEYS.
          05 RS-KY OCCURS 256.
             10 RS-KY-TEXT PIC X(4096).
             10 RS-KY-LEN PIC S9(9) COMP-5.

      * Route metadata extracted from canonical route JSON.
       01 RM-NAME PIC X(256).
       01 RM-NAMELEN PIC S9(9) COMP-5.
       01 RM-MODEL PIC X(512).
       01 RM-MODELLEN PIC S9(9) COMP-5.
       01 RM-BASE PIC X(4096).
       01 RM-BASELEN PIC S9(9) COMP-5.
       01 RM-BILLING PIC X(16).
       01 RM-BILLINGLEN PIC S9(9) COMP-5.
       01 RM-GOODFOR-PRESENT PIC S9(4) COMP-5.
       01 RM-GOODFOR PIC X(1024).
       01 RM-GOODFORLEN PIC S9(9) COMP-5.
       01 RM-PRICE-PRESENT PIC S9(4) COMP-5.
       01 RM-EFFORTS-COUNT PIC S9(9) COMP-5.
       01 RM-EFFORTS.
          05 RM-EF OCCURS 64.
             10 RM-EF-TEXT PIC X(64).
             10 RM-EF-LEN PIC S9(9) COMP-5.
       01 RM-CRED-PRESENT PIC S9(4) COMP-5.
       01 RM-CRED PIC X(4096).
       01 RM-CREDLEN PIC S9(9) COMP-5.
       01 RM-CLAUDE-PRESENT PIC S9(4) COMP-5.
       01 RM-CLAUDE PIC X(4096).
       01 RM-CLAUDELEN PIC S9(9) COMP-5.
       01 RM-CONTEXT-PRESENT PIC S9(4) COMP-5.
       01 RM-CONTEXT PIC S9(18) COMP-5.
       01 RM-SHORTEN-PRESENT PIC S9(4) COMP-5.
       01 RM-SHORTEN PIC S9(18) COMP-5.
       01 RM-STREAM PIC S9(4) COMP-5.
       01 RM-TIMEOUT PIC S9(18) COMP-5.
       01 RM-SPENDS-MONEY PIC S9(4) COMP-5.
       01 RM-READY-STATE PIC S9(4) COMP-5.
       01 RM-READY-NOTE PIC X(512).
       01 RM-READY-NOTELEN PIC S9(9) COMP-5.
       01 RM-COST-LABEL PIC X(512).
       01 RM-COST-LABELLEN PIC S9(9) COMP-5.
       01 RM-WORDS PIC X(4096).
       01 RM-WORDSLEN PIC S9(9) COMP-5.
       01 RM-USE-EFFORT PIC S9(4) COMP-5.
       01 RM-ERRKIND PIC S9(4) COMP-5.
       01 RM-ERRTEXT PIC X(512).
       01 RM-ERRTEXTLEN PIC S9(9) COMP-5.
       01 RS-RTS-CNT PIC S9(9) COMP-5.
       01 RS-CANDIDATES.
          05 RS-CAND OCCURS 128.
             10 RS-CAND-TEXT PIC X(256).
             10 RS-CAND-LEN PIC S9(9) COMP-5.
       01 RS-CAND-COUNT PIC S9(9) COMP-5.
       01 RS-SUGGEST-PRESENT PIC S9(4) COMP-5.
       01 RS-SUGGEST PIC X(256).
       01 RS-SUGGESTLEN PIC S9(9) COMP-5.
       01 RS-Q PIC X(256).
       01 RS-QLEN PIC S9(9) COMP-5.
       01 RS-QCH PIC X.
       01 RS-QORD PIC S9(9) COMP-5.
       01 RS-MATCH-COUNT PIC S9(9) COMP-5.
       01 RS-MATCH-ONLY PIC X(256).
       01 RS-MATCH-ONLYLEN PIC S9(9) COMP-5.
       01 RS-TOK-START PIC S9(9) COMP-5.
       01 RS-TOK-END PIC S9(9) COMP-5.
       01 RS-TOK PIC X(256).
       01 RS-TOKLEN PIC S9(9) COMP-5.
       01 RS-TOK-MATCH PIC S9(4) COMP-5.
       01 RS-LEV-A PIC X(256).
       01 RS-LEV-ALEN PIC S9(9) COMP-5.
       01 RS-LEV-B PIC X(256).
       01 RS-LEV-BLEN PIC S9(9) COMP-5.
       01 RS-LEV-ROW PIC X(256) OCCURS 2.
       01 RS-LEV-CUR PIC S9(9) COMP-5 OCCURS 257.
       01 RS-LEV-PREV PIC S9(9) COMP-5 OCCURS 257.
       01 RS-LEV-I PIC S9(9) COMP-5.
       01 RS-LEV-J PIC S9(9) COMP-5.
       01 RS-LEV-COST PIC S9(9) COMP-5.
       01 RS-LEV-DIST PIC S9(9) COMP-5.
       01 RS-ROUTE-CAND-IDX PIC S9(9) COMP-5.

      * Offer and specialist output.
       01 RS-OFFER-COUNT PIC S9(9) COMP-5.
       01 RS-OFFERS.
          05 RS-OF OCCURS 64.
             10 RS-OF-ROUTE PIC X(256).
             10 RS-OF-ROUTELEN PIC S9(9) COMP-5.
             10 RS-OF-WORDS PIC X(4096).
             10 RS-OF-WORDSLEN PIC S9(9) COMP-5.
       01 RS-EXCL-COUNT PIC S9(9) COMP-5.
       01 RS-EXCLS.
          05 RS-EX OCCURS 64.
             10 RS-EX-ROUTE PIC X(256).
             10 RS-EX-ROUTELEN PIC S9(9) COMP-5.
             10 RS-EX-REASON PIC X(512).
             10 RS-EX-REASONLEN PIC S9(9) COMP-5.
       01 RS-SPEC-COUNT PIC S9(9) COMP-5.
       01 RS-SPECS.
          05 RS-SP OCCURS 64.
             10 RS-SP-ROLE PIC X(256).
             10 RS-SP-ROLELEN PIC S9(9) COMP-5.
             10 RS-SP-SUMMARY PIC X(8192).
             10 RS-SP-SUMMARYLEN PIC S9(9) COMP-5.
             10 RS-SP-ROUTES-COUNT PIC S9(9) COMP-5.
             10 RS-SP-ROUTES.
                15 RS-SP-RT OCCURS 64.
                   20 RS-SP-RT-TEXT PIC X(256).
                   20 RS-SP-RT-LEN PIC S9(9) COMP-5.
             10 RS-SP-PREF-PRESENT PIC S9(4) COMP-5.
             10 RS-SP-PREF PIC X(256).
             10 RS-SP-PREF-LEN PIC S9(9) COMP-5.
             10 RS-SP-EFF-PRESENT PIC S9(4) COMP-5.
             10 RS-SP-EFF PIC X(256).
             10 RS-SP-EFF-LEN PIC S9(9) COMP-5.
             10 RS-SP-CAN-READ PIC S9(4) COMP-5.
             10 RS-SP-CAN-WRITE PIC S9(4) COMP-5.
             10 RS-SP-WEB PIC S9(4) COMP-5.
             10 RS-SP-SEARCH PIC S9(4) COMP-5.
             10 RS-SP-REQ PIC S9(9) COMP-5.
             10 RS-SP-TOOL PIC S9(9) COMP-5.
             10 RS-SP-WALL PIC S9(9) COMP-5.
             10 RS-SP-CONC PIC S9(9) COMP-5.
       01 RS-DELEGATION PIC X(16).
       01 RS-DELEGATIONLEN PIC S9(9) COMP-5.
       01 RS-CHOSEN-SPENDS PIC S9(4) COMP-5.
       01 RS-VIEW-CHECK-DONE PIC S9(4) COMP-5.
       01 RS-VIEW-ERR PIC X(512).
       01 RS-PARENT-PATH PIC X(4096).
       01 RS-PARENT-LEN PIC S9(9) COMP-5.
       01 RS-TOP-PATH PIC X(4096).
       01 RS-TOP-LEN PIC S9(9) COMP-5.
       01 RS-CUR-PATH PIC X(4096).
       01 RS-CUR-LEN PIC S9(9) COMP-5.
       01 RS-TMP-PATH PIC X(4096).
       01 RS-TMP-PATHLEN PIC S9(9) COMP-5.
       01 RS-PROBE-PATH PIC X(4096).
       01 RS-PROBE-LEN PIC S9(9) COMP-5.
       01 RS-PART-PRESENT PIC S9(4) COMP-5.
       01 RS-PART PIC X(8192).
       01 RS-PARTLEN PIC S9(9) COMP-5.
       01 RS-EFF-PART PIC X(8192).
       01 RS-EFF-PARTLEN PIC S9(9) COMP-5.
       01 RS-LIM-PART PIC X(512).
       01 RS-LIM-PARTLEN PIC S9(9) COMP-5.
       01 RS-TMP-STR PIC X(8192).
       01 RS-TMP-STRLEN PIC S9(9) COMP-5.
       01 RS-PATH-CMP-A PIC X(4096).
       01 RS-PATH-CMP-ALEN PIC S9(9) COMP-5.
       01 RS-PATH-CMP-B PIC X(4096).
       01 RS-PATH-CMP-BLEN PIC S9(9) COMP-5.
       01 RS-PATH-CMP-COVERED PIC S9(4) COMP-5.
       01 RS-QUOTE-I PIC S9(9) COMP-5.
       01 RS-QUOTE-OUT PIC X(8192).
       01 RS-QUOTE-OUTLEN PIC S9(9) COMP-5.
       01 RS-SCAN-ERR PIC X(512).
       01 RS-SCAN-ERRLEN PIC S9(9) COMP-5.
       01 RS-KEY-DUP PIC S9(4) COMP-5.
       01 RS-SKIP PIC S9(4) COMP-5.
       01 RS-SUGGEST-LIMIT PIC S9(4) COMP-5.
       01 RS-ARR-COUNT PIC S9(9) COMP-5.
       01 RS-OI PIC S9(9) COMP-5.
       01 RS-SI PIC S9(9) COMP-5.
       01 RS-SJ PIC S9(9) COMP-5.
       01 RS-BI PIC S9(9) COMP-5.
       01 RS-OUT-J PIC S9(9) COMP-5.
       01 RS-FJ PIC S9(9) COMP-5.
       01 RS-FN PIC S9(9) COMP-5.
       01 RS-AJ PIC S9(9) COMP-5.
       01 RS-ARR.
          05 RS-AR OCCURS 64.
             10 RS-AR-TEXT PIC X(256).
             10 RS-AR-LEN PIC S9(9) COMP-5.

      * Specialist role fields extracted from ROLE-OPEN.
       01 SP-FROM PIC X(16).
       01 SP-FROM-LEN PIC S9(9) COMP-5.
       01 SP-ABOUT-PRESENT PIC S9(4) COMP-5.
       01 SP-ABOUT-LEN PIC S9(9) COMP-5.
       01 SP-ABOUT PIC X(65536).
       01 SP-ROUTE-COUNT PIC S9(9) COMP-5.
       01 SP-ROUTES.
          05 SP-RT OCCURS 64.
             10 SP-RT-TEXT PIC X(256).
             10 SP-RT-LEN PIC S9(9) COMP-5.
       01 SP-PREF-PRESENT PIC S9(4) COMP-5.
       01 SP-PREF-LEN PIC S9(9) COMP-5.
       01 SP-PREF PIC X(256).
       01 SP-EFFORT-PRESENT PIC S9(4) COMP-5.
       01 SP-EFFORT-LEN PIC S9(9) COMP-5.
       01 SP-EFFORT PIC X(256).
       01 SP-SYS-PRESENT PIC S9(4) COMP-5.
       01 SP-SYS-LEN PIC S9(9) COMP-5.
       01 SP-SYS PIC X(131200).
       01 SP-VIEW-PRESENT PIC S9(4) COMP-5.
       01 SP-VIEW-READ-COUNT PIC S9(9) COMP-5.
       01 SP-VIEW-READS.
          05 SP-VR OCCURS 32.
             10 SP-VR-TEXT PIC X(4096).
             10 SP-VR-LEN PIC S9(9) COMP-5.
       01 SP-VIEW-WRITE-COUNT PIC S9(9) COMP-5.
       01 SP-VIEW-WRITES.
          05 SP-VW OCCURS 32.
             10 SP-VW-TEXT PIC X(4096).
             10 SP-VW-LEN PIC S9(9) COMP-5.
       01 SP-VIEW-TIMEOUT PIC S9(18) COMP-5.
       01 SP-VIEW-MAXOUT PIC S9(18) COMP-5.
       01 SP-LIM-REQ PIC S9(18) COMP-5.
       01 SP-LIM-TOOL PIC S9(18) COMP-5.
       01 SP-LIM-WALL PIC S9(18) COMP-5.
       01 SP-LIM-SUBREQ PIC S9(18) COMP-5.
       01 SP-LIM-SEARCH PIC S9(18) COMP-5.
       01 SP-LIM-CONC PIC S9(18) COMP-5.

      * Canonicalized view paths for specialist intersection.
       01 CV-LEAD-READ-COUNT PIC S9(9) COMP-5.
       01 CV-LEAD-READS.
          05 CV-LR OCCURS 32.
             10 CV-LR-TEXT PIC X(4096).
             10 CV-LR-LEN PIC S9(9) COMP-5.
       01 CV-LEAD-WRITE-COUNT PIC S9(9) COMP-5.
       01 CV-LEAD-WRITES.
          05 CV-LW OCCURS 32.
             10 CV-LW-TEXT PIC X(4096).
             10 CV-LW-LEN PIC S9(9) COMP-5.
       01 CV-SPEC-READ-COUNT PIC S9(9) COMP-5.
       01 CV-SPEC-READS.
          05 CV-SR OCCURS 32.
             10 CV-SR-TEXT PIC X(4096).
             10 CV-SR-LEN PIC S9(9) COMP-5.
       01 CV-SPEC-WRITE-COUNT PIC S9(9) COMP-5.
       01 CV-SPEC-WRITES.
          05 CV-SW OCCURS 32.
             10 CV-SW-TEXT PIC X(4096).
             10 CV-SW-LEN PIC S9(9) COMP-5.
       01 CV-A PIC X(4096).
       01 CV-ALEN PIC S9(9) COMP-5.
       01 CV-B PIC X(4096).
       01 CV-BLEN PIC S9(9) COMP-5.
       01 CV-COVERED PIC S9(4) COMP-5.
       01 CV-HERE-DONE PIC S9(4) COMP-5.
       01 CV-HERE-REAL PIC X(4096).
       01 CV-HERE-REALLEN PIC S9(9) COMP-5.
       01 CV-FOUND PIC S9(4) COMP-5.

      * Specialist evaluation working fields.
       01 EV-SPEC-JSON PIC X(1048576).
       01 EV-SPEC-JSONLEN PIC S9(9) COMP-5.
       01 EV-ERR PIC X(512).
       01 EV-ELIGIBLE-COUNT PIC S9(9) COMP-5.
       01 EV-ELIGIBLE.
          05 EV-EL OCCURS 64.
             10 EV-EL-TEXT PIC X(256).
             10 EV-EL-LEN PIC S9(9) COMP-5.
       01 EV-PREF-ROUTE-PRESENT PIC S9(4) COMP-5.
       01 EV-PREF-ROUTE PIC X(256).
       01 EV-PREF-ROUTELEN PIC S9(9) COMP-5.
       01 EV-CAN-READ PIC S9(4) COMP-5.
       01 EV-CAN-WRITE PIC S9(4) COMP-5.
       01 EV-MAX-REQ PIC S9(9) COMP-5.
       01 EV-MAX-TOOL PIC S9(9) COMP-5.
       01 EV-MAX-WALL PIC S9(9) COMP-5.
       01 EV-MAX-CONC PIC S9(9) COMP-5.
       01 EV-PURPOSE-PRESENT PIC S9(4) COMP-5.
       01 EV-PURPOSE PIC X(4096).
       01 EV-PURPOSELEN PIC S9(9) COMP-5.
       01 EV-ACCESS PIC X(128).
       01 EV-ACCESSLEN PIC S9(9) COMP-5.
       01 EV-BRIEFS PIC X(8192).
       01 EV-BRIEFSLEN PIC S9(9) COMP-5.
       01 EV-SUMMARY PIC X(8192).
       01 EV-SUMMARYLEN PIC S9(9) COMP-5.
       01 EV-SP-NAME PIC X(256).
       01 EV-SP-NAMELEN PIC S9(9) COMP-5.
       01 EV-ROUTE-BRIEF PIC X(1024).
       01 EV-ROUTE-BRIEFLEN PIC S9(9) COMP-5.
       01 EV-ROUTE-BRIEF2 PIC X(1024).
       01 EV-ROUTE-BRIEF2LEN PIC S9(9) COMP-5.
       01 EV-PROJ-OPTIN PIC S9(4) COMP-5.
       01 EV-PROJ-ROOT PIC X(4096).
       01 EV-PROJ-ROOTLEN PIC S9(9) COMP-5.
       01 EV-PROJ-FOUND PIC S9(4) COMP-5.
       01 EV-OPTIN-DIR PIC X(4096).
       01 EV-OPTIN-DIRLEN PIC S9(9) COMP-5.
       01 EV-OPTIN-NAME PIC X(256).
       01 EV-OPTIN-NAMELEN PIC S9(9) COMP-5.
       01 EV-COLON PIC S9(9) COMP-5.
       01 EV-SP-LIM-REQ PIC S9(9) COMP-5.
       01 EV-SP-LIM-TOOL PIC S9(9) COMP-5.
       01 EV-SP-LIM-WALL PIC S9(9) COMP-5.
       01 EV-SP-LIM-CONC PIC S9(9) COMP-5.

      * Keys scan and helper state.
       01 KS-DIR PIC X(4096).
       01 KS-DIRLEN PIC S9(9) COMP-5.
       01 KS-BUF PIC X(262144).
       01 KS-BUFLEN PIC S9(9) COMP-5.
       01 KS-BUFMAX PIC S9(9) COMP-5 VALUE 262144.
       01 KS-COUNT PIC S9(9) COMP-5.
       01 KS-OFF PIC S9(9) COMP-5.
       01 KS-TYPE PIC X.
       01 KS-NAME PIC X(1024).
       01 KS-NAMELEN PIC S9(9) COMP-5.
       01 KS-STEM PIC X(1024).
       01 KS-STEMLEN PIC S9(9) COMP-5.
       01 KS-DOTPOS PIC S9(9) COMP-5.
       01 KS-FILE PIC X(4096).
       01 KS-FILELEN PIC S9(9) COMP-5.
       01 KS-RAW PIC X(4194304).
       01 KS-RAWLEN PIC S9(9) COMP-5.
       01 KS-ROOT PIC S9(9) COMP-5.
       01 KS-CHILD PIC S9(9) COMP-5.
       01 KS-TYPE2 PIC S9(9) COMP-5.
       01 KS-KEY PIC X(256).
       01 KS-KEYLEN PIC S9(9) COMP-5.
       01 KS-STR PIC X(4096).
       01 KS-STRLEN PIC S9(9) COMP-5.
       01 KS-ERR PIC X(512).
       01 KS-ERRPOS PIC S9(9) COMP-5.
       01 KS-RC PIC S9(9) COMP-5.
       01 KS-HAS-EXT PIC S9(4) COMP-5.
       01 KS-EXT PIC X(16).
       01 KS-EXTLEN PIC S9(9) COMP-5.
       01 KS-LOOPBACK PIC S9(4) COMP-5.
       01 KS-I PIC S9(9) COMP-5.
       01 KS-J PIC S9(9) COMP-5.
       01 KS-N PIC S9(9) COMP-5.
       01 KS-OK PIC S9(9) COMP-5.
       01 KS-AUTH PIC X(4096).
       01 KS-AUTHLEN PIC S9(9) COMP-5.
       01 KS-HOST PIC X(4096).
       01 KS-HOSTLEN PIC S9(9) COMP-5.
       01 KS-PORT PIC X(4096).
       01 KS-PORTLEN PIC S9(9) COMP-5.
       01 KS-CH PIC X.
       01 KS-ORD PIC S9(9) COMP-5.

       LINKAGE SECTION.
       01 L-CONFIG PIC X(4096).
       01 L-CONFIGLEN PIC S9(9) COMP-5.
       01 L-ROLE PIC X(256).
       01 L-ROLELEN PIC S9(9) COMP-5.
       01 L-ROUTE PIC X(256).
       01 L-ROUTELEN PIC S9(9) COMP-5.
       01 L-HERE PIC X(4096).
       01 L-HERELEN PIC S9(9) COMP-5.
       01 L-JSON PIC X(4194304).
       01 L-JSONMAX PIC S9(9) COMP-5.
       01 L-JSONLEN PIC S9(9) COMP-5.
       01 L-ROUTE-NAME PIC X(256).
       01 L-ROUTE-NAMEMAX PIC S9(9) COMP-5.
       01 L-ROUTE-NAMELEN PIC S9(9) COMP-5.
       01 L-ERR PIC X(512).
       PROCEDURE DIVISION.
       ENTRY "ROLE-SETTINGS" USING L-CONFIG L-CONFIGLEN L-ROLE
             L-ROLELEN L-ROUTE L-ROUTELEN L-HERE L-HERELEN
             L-JSON L-JSONMAX L-JSONLEN L-ROUTE-NAME
             L-ROUTE-NAMEMAX L-ROUTE-NAMELEN L-ERR.
           MOVE SPACES TO L-ERR L-JSON
           MOVE 0 TO L-JSONLEN L-ROUTE-NAMELEN RS-FAIL
           PERFORM RS-INIT
           MOVE L-CONFIG(1:L-CONFIGLEN) TO RS-CONFIG(1:L-CONFIGLEN)
           MOVE L-CONFIGLEN TO RS-CONFIGLEN
           MOVE L-ROLE(1:L-ROLELEN) TO RS-NAME(1:L-ROLELEN)
           MOVE L-ROLELEN TO RS-NAMELEN
           MOVE L-ROUTE(1:L-ROUTELEN) TO RS-ROUTE-IN(1:L-ROUTELEN)
           MOVE L-ROUTELEN TO RS-ROUTE-INLEN
           MOVE L-HERE(1:L-HERELEN) TO RS-HERE(1:L-HERELEN)
           MOVE L-HERELEN TO RS-HERELEN
           PERFORM RS-OPEN-LEAD
           IF RS-FAIL = 0
              PERFORM RS-VALIDATE-ROLE
           END-IF
           IF RS-FAIL = 0
              PERFORM RS-SELECT-ROUTE
           END-IF
           IF RS-FAIL = 0
              PERFORM RS-LOAD-CHOSEN-ROUTE
           END-IF
           IF RS-FAIL = 0
              PERFORM RS-VALIDATE-LIMITS
           END-IF
           IF RS-FAIL = 0
              PERFORM RS-ASSEMBLE-OFFERS
           END-IF
           IF RS-FAIL = 0
              PERFORM RS-ASSEMBLE-SPECIALISTS
           END-IF
           IF RS-FAIL = 0
              PERFORM RS-FINISH-CONFIG
           END-IF
           IF RS-FAIL = 0
              PERFORM RS-BUILD-OUTPUT
              IF RS-FAIL = 0 AND RS-OUTLEN > L-JSONMAX
                 MOVE 1 TO RS-FAIL
                 MOVE "resource_limit: canonical settings too large"
                   TO RS-ERR
              END-IF
           END-IF
           IF RS-FAIL = 1
              MOVE RS-ERR TO L-ERR
              GOBACK
           END-IF
           MOVE RS-OUT(1:RS-OUTLEN) TO L-JSON(1:RS-OUTLEN)
           MOVE RS-OUTLEN TO L-JSONLEN
           MOVE RS-ROUTE-NAME(1:RS-ROUTE-NAMELEN)
             TO L-ROUTE-NAME(1:RS-ROUTE-NAMELEN)
           MOVE RS-ROUTE-NAMELEN TO L-ROUTE-NAMELEN
           GOBACK.

       RS-INIT.
           MOVE 0 TO RS-OUTLEN RS-FAIL RS-OFFER-COUNT
           MOVE 0 TO RS-EXCL-COUNT RS-SPEC-COUNT RS-KEY-COUNT
           MOVE 0 TO RS-VIEW-PRESENT RS-SYS-PRESENT RS-STOP-PRESENT
           MOVE 0 TO RS-FROM-LEN RS-LIKE-PRESENT RS-LIKE-LEN
           MOVE 0 TO RS-ABOUT-PRESENT RS-ABOUT-LEN RS-ROUTE-COUNT
           MOVE 0 TO RS-PREF-PRESENT RS-PREF-LEN RS-EFFORT-PRESENT
           MOVE 0 TO RS-EFFORT-LEN RS-SUB-PRESENT RS-SUB-COUNT
           MOVE 0 TO RS-DEL-COUNT RS-AUTO RS-DELEG-PRESENT
           MOVE 0 TO RS-DELEG-LEN RS-ALLOW-COUNT RS-WEB
           MOVE 0 TO RS-SEARCH-PRESENT RS-SEARCH-LEN RS-CLARIFY
           MOVE 0 TO RS-MCP-COUNT RS-TOOLS-COUNT RS-GUIDANCE
           MOVE 0 TO RS-VIEW-READ-COUNT RS-VIEW-WRITE-COUNT
           MOVE 60 TO RS-VIEW-TIMEOUT
           MOVE 16384 TO RS-VIEW-MAXOUT
           MOVE 20 TO RS-LIM-REQ
           MOVE 40 TO RS-LIM-TOOL
           MOVE 600 TO RS-LIM-WALL
           MOVE 100 TO RS-LIM-SUBREQ
           MOVE 40 TO RS-LIM-SEARCH
           MOVE 8 TO RS-LIM-CONC
           MOVE "1.00" TO RS-STOP-WARN
           MOVE 4 TO RS-STOP-WARNLEN
           MOVE "5.00" TO RS-STOP-USD
           MOVE 4 TO RS-STOP-USDLEN
           MOVE 1 TO RS-GUIDANCE
           MOVE 0 TO RS-ROUTE-NAMELEN
           MOVE SPACES TO RS-ERR RS-FROM RS-LIKE RS-ABOUT
             RS-PREF RS-EFFORT RS-DELEG RS-SEARCH RS-SYS
           MOVE SPACES TO RS-ROUTE-NAME RS-DELEGATION
           MOVE 0 TO RS-DELEGATIONLEN.

       RS-OPEN-LEAD.
           MOVE SPACES TO RS-ERR
           MOVE 0 TO RS-ROLE-JSONLEN
           CALL "ROLE-OPEN" USING RS-CONFIG RS-CONFIGLEN
             RS-NAME RS-NAMELEN RS-HERE RS-HERELEN
             RS-ROLE-JSON RS-ROLE-JSONMAX RS-ROLE-JSONLEN RS-ERR
           IF RS-ERR NOT = SPACES
              MOVE 1 TO RS-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO RS-STOP-PRESENT RS-LIMITS-PRESENT
           CALL "ROLE-LAST-OPTION-PRESENCE" USING RS-STOP-PRESENT
             RS-LIMITS-PRESENT
           PERFORM RS-EXTRACT-LEAD.

       RS-EXTRACT-LEAD.
           MOVE SPACES TO RS-JERR
           CALL "JSON-PARSE" USING RS-ROLE-JSON RS-ROLE-JSONLEN
             RS-ROOT RS-JERR RS-JERRPOS
           IF RS-ROOT = 0
              MOVE 1 TO RS-FAIL
              MOVE "invalid canonical role JSON" TO RS-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE "from" TO RS-KEY
           MOVE 4 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD > 0
              CALL "JSON-GET-STRING" USING RS-CHILD RS-STR
                1048576 RS-STRLEN RS-JERR
              IF RS-JERR = SPACES AND RS-STRLEN <= 16
                 MOVE RS-STRLEN TO RS-FROM-LEN
                 IF RS-STRLEN > 0
                    MOVE RS-STR(1:RS-STRLEN)
                      TO RS-FROM(1:RS-STRLEN)
                 END-IF
              END-IF
           END-IF
           MOVE "like" TO RS-KEY
           MOVE 4 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD > 0
              CALL "JSON-TYPE" USING RS-CHILD RS-TYPE
              IF RS-TYPE = 3
                 CALL "JSON-GET-STRING" USING RS-CHILD RS-STR
                   1048576 RS-STRLEN RS-JERR
                 IF RS-JERR = SPACES AND RS-STRLEN <= 256
                    MOVE 1 TO RS-LIKE-PRESENT
                    MOVE RS-STRLEN TO RS-LIKE-LEN
                    IF RS-STRLEN > 0
                       MOVE RS-STR(1:RS-STRLEN)
                         TO RS-LIKE(1:RS-STRLEN)
                    END-IF
                 END-IF
              END-IF
           END-IF
           MOVE "about" TO RS-KEY
           MOVE 5 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD > 0
              CALL "JSON-TYPE" USING RS-CHILD RS-TYPE
              IF RS-TYPE = 3
                 CALL "JSON-GET-STRING" USING RS-CHILD RS-ABOUT
                   RS-MAX-ABOUT RS-ABOUT-LEN RS-JERR
                 IF RS-JERR = SPACES
                    MOVE 1 TO RS-ABOUT-PRESENT
                 END-IF
              END-IF
           END-IF
           MOVE "routes" TO RS-KEY
           MOVE 6 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD > 0
              PERFORM RS-EXTRACT-ROUTES
           END-IF
           MOVE "preferred_model" TO RS-KEY
           MOVE 15 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD > 0
              CALL "JSON-TYPE" USING RS-CHILD RS-TYPE
              IF RS-TYPE = 3
                 CALL "JSON-GET-STRING" USING RS-CHILD RS-STR
                   1048576 RS-STRLEN RS-JERR
                 IF RS-JERR = SPACES AND RS-STRLEN <= 256
                    MOVE 1 TO RS-PREF-PRESENT
                    MOVE RS-STRLEN TO RS-PREF-LEN
                    IF RS-STRLEN > 0
                       MOVE RS-STR(1:RS-STRLEN)
                         TO RS-PREF(1:RS-STRLEN)
                    END-IF
                 END-IF
              END-IF
           END-IF
           MOVE "effort" TO RS-KEY
           MOVE 6 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD > 0
              CALL "JSON-TYPE" USING RS-CHILD RS-TYPE
              IF RS-TYPE = 3
                 CALL "JSON-GET-STRING" USING RS-CHILD RS-STR
                   1048576 RS-STRLEN RS-JERR
                 IF RS-JERR = SPACES AND RS-STRLEN <= 256
                    MOVE 1 TO RS-EFFORT-PRESENT
                    MOVE RS-STRLEN TO RS-EFFORT-LEN
                    IF RS-STRLEN > 0
                       MOVE RS-STR(1:RS-STRLEN)
                         TO RS-EFFORT(1:RS-STRLEN)
                    END-IF
                 END-IF
              END-IF
           END-IF
           MOVE "subagents" TO RS-KEY
           MOVE 9 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD > 0
              CALL "JSON-TYPE" USING RS-CHILD RS-TYPE
              IF RS-TYPE = 2
                 MOVE 1 TO RS-SUB-PRESENT
                 PERFORM RS-EXTRACT-SUBS
              END-IF
           END-IF
           MOVE "delegate_roles" TO RS-KEY
           MOVE 14 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD > 0
              PERFORM RS-EXTRACT-DELS
           END-IF
           MOVE "auto_delegate" TO RS-KEY
           MOVE 13 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD > 0
              CALL "JSON-GET-BOOL" USING RS-CHILD RS-VAL RS-OK
              IF RS-OK = 1
                 MOVE RS-VAL TO RS-AUTO
              END-IF
           END-IF
           MOVE "delegation" TO RS-KEY
           MOVE 10 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD > 0
              CALL "JSON-TYPE" USING RS-CHILD RS-TYPE
              IF RS-TYPE = 3
                 CALL "JSON-GET-STRING" USING RS-CHILD RS-STR
                   1048576 RS-STRLEN RS-JERR
                 IF RS-JERR = SPACES AND RS-STRLEN <= 16
                    MOVE 1 TO RS-DELEG-PRESENT
                    MOVE RS-STRLEN TO RS-DELEG-LEN
                    IF RS-STRLEN > 0
                       MOVE RS-STR(1:RS-STRLEN)
                         TO RS-DELEG(1:RS-STRLEN)
                    END-IF
                 END-IF
              END-IF
           END-IF
           MOVE "allow_project_roles" TO RS-KEY
           MOVE 19 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD > 0
              PERFORM RS-EXTRACT-ALLOWS
           END-IF
           MOVE "web" TO RS-KEY
           MOVE 3 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD > 0
              CALL "JSON-GET-BOOL" USING RS-CHILD RS-VAL RS-OK
              IF RS-OK = 1
                 MOVE RS-VAL TO RS-WEB
              END-IF
           END-IF
           MOVE "search" TO RS-KEY
           MOVE 6 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD > 0
              CALL "JSON-TYPE" USING RS-CHILD RS-TYPE
              IF RS-TYPE = 3
                 CALL "JSON-GET-STRING" USING RS-CHILD RS-STR
                   1048576 RS-STRLEN RS-JERR
                 IF RS-JERR = SPACES AND RS-STRLEN <= 256
                    MOVE 1 TO RS-SEARCH-PRESENT
                    MOVE RS-STRLEN TO RS-SEARCH-LEN
                    IF RS-STRLEN > 0
                       MOVE RS-STR(1:RS-STRLEN)
                         TO RS-SEARCH(1:RS-STRLEN)
                    END-IF
                 END-IF
              END-IF
           END-IF
           MOVE "clarify" TO RS-KEY
           MOVE 7 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD > 0
              CALL "JSON-GET-BOOL" USING RS-CHILD RS-VAL RS-OK
              IF RS-OK = 1
                 MOVE RS-VAL TO RS-CLARIFY
              END-IF
           END-IF
           MOVE "mcp" TO RS-KEY
           MOVE 3 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD > 0
              PERFORM RS-EXTRACT-MCP
           END-IF
           MOVE "tools" TO RS-KEY
           MOVE 5 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD > 0
              PERFORM RS-EXTRACT-TOOLS
           END-IF
           MOVE "tool_guidance" TO RS-KEY
           MOVE 13 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD > 0
              CALL "JSON-GET-BOOL" USING RS-CHILD RS-VAL RS-OK
              IF RS-OK = 1
                 MOVE RS-VAL TO RS-GUIDANCE
              END-IF
           END-IF
           MOVE "system_prompt" TO RS-KEY
           MOVE 13 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD > 0
              CALL "JSON-TYPE" USING RS-CHILD RS-TYPE
              IF RS-TYPE = 3
                 CALL "JSON-GET-STRING" USING RS-CHILD RS-SYS
                   RS-MAX-SYS RS-SYS-LEN RS-JERR
                 IF RS-JERR = SPACES
                    MOVE 1 TO RS-SYS-PRESENT
                 END-IF
              END-IF
           END-IF
           MOVE "view" TO RS-KEY
           MOVE 4 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD > 0
              CALL "JSON-TYPE" USING RS-CHILD RS-TYPE
              IF RS-TYPE = 1
                 MOVE 1 TO RS-VIEW-PRESENT
                 PERFORM RS-EXTRACT-VIEW-LEAD
              END-IF
           END-IF
           PERFORM RS-EXTRACT-LIMITS-LEAD
           PERFORM RS-EXTRACT-STOP-LEAD.

       RS-EXTRACT-ROUTES.
           CALL "JSON-ARRAY-COUNT" USING RS-CHILD RS-CNT
           IF RS-CNT > 64
              MOVE 64 TO RS-CNT
           END-IF
           MOVE 0 TO RS-ROUTE-COUNT
           PERFORM VARYING RS-I FROM 1 BY 1 UNTIL RS-I > RS-CNT
              CALL "JSON-ARRAY-AT" USING RS-CHILD RS-I RS-ITEM
              CALL "JSON-GET-STRING" USING RS-ITEM RS-STR
                1048576 RS-STRLEN RS-JERR
              IF RS-JERR = SPACES AND RS-STRLEN <= 256
                 ADD 1 TO RS-ROUTE-COUNT
                 MOVE RS-STRLEN TO RS-RT-LEN(RS-ROUTE-COUNT)
                 IF RS-STRLEN > 0
                    MOVE RS-STR(1:RS-STRLEN)
                      TO RS-RT-TEXT(RS-ROUTE-COUNT)(1:RS-STRLEN)
                 END-IF
              END-IF
           END-PERFORM.

       RS-EXTRACT-SUBS.
           CALL "JSON-ARRAY-COUNT" USING RS-CHILD RS-CNT
           IF RS-CNT > 64
              MOVE 64 TO RS-CNT
           END-IF
           MOVE 0 TO RS-SUB-COUNT
           PERFORM VARYING RS-I FROM 1 BY 1 UNTIL RS-I > RS-CNT
              CALL "JSON-ARRAY-AT" USING RS-CHILD RS-I RS-ITEM
              CALL "JSON-GET-STRING" USING RS-ITEM RS-STR
                1048576 RS-STRLEN RS-JERR
              IF RS-JERR = SPACES AND RS-STRLEN <= 256
                 ADD 1 TO RS-SUB-COUNT
                 MOVE RS-STRLEN TO RS-SB-LEN(RS-SUB-COUNT)
                 IF RS-STRLEN > 0
                    MOVE RS-STR(1:RS-STRLEN)
                      TO RS-SB-TEXT(RS-SUB-COUNT)(1:RS-STRLEN)
                 END-IF
              END-IF
           END-PERFORM.

       RS-EXTRACT-DELS.
           CALL "JSON-ARRAY-COUNT" USING RS-CHILD RS-CNT
           IF RS-CNT > 64
              MOVE 64 TO RS-CNT
           END-IF
           MOVE 0 TO RS-DEL-COUNT
           PERFORM VARYING RS-I FROM 1 BY 1 UNTIL RS-I > RS-CNT
              CALL "JSON-ARRAY-AT" USING RS-CHILD RS-I RS-ITEM
              CALL "JSON-GET-STRING" USING RS-ITEM RS-STR
                1048576 RS-STRLEN RS-JERR
              IF RS-JERR = SPACES AND RS-STRLEN <= 256
                 ADD 1 TO RS-DEL-COUNT
                 MOVE RS-STRLEN TO RS-DL-LEN(RS-DEL-COUNT)
                 IF RS-STRLEN > 0
                    MOVE RS-STR(1:RS-STRLEN)
                      TO RS-DL-TEXT(RS-DEL-COUNT)(1:RS-STRLEN)
                 END-IF
              END-IF
           END-PERFORM.

       RS-EXTRACT-ALLOWS.
           CALL "JSON-ARRAY-COUNT" USING RS-CHILD RS-CNT
           IF RS-CNT > 64
              MOVE 64 TO RS-CNT
           END-IF
           MOVE 0 TO RS-ALLOW-COUNT
           PERFORM VARYING RS-I FROM 1 BY 1 UNTIL RS-I > RS-CNT
              CALL "JSON-ARRAY-AT" USING RS-CHILD RS-I RS-ITEM
              CALL "JSON-GET-STRING" USING RS-ITEM RS-STR
                1048576 RS-STRLEN RS-JERR
              IF RS-JERR = SPACES AND RS-STRLEN <= 256
                 ADD 1 TO RS-ALLOW-COUNT
                 MOVE RS-STRLEN TO RS-AL-LEN(RS-ALLOW-COUNT)
                 IF RS-STRLEN > 0
                    MOVE RS-STR(1:RS-STRLEN)
                      TO RS-AL-TEXT(RS-ALLOW-COUNT)(1:RS-STRLEN)
                 END-IF
              END-IF
           END-PERFORM.

       RS-EXTRACT-MCP.
           CALL "JSON-ARRAY-COUNT" USING RS-CHILD RS-CNT
           IF RS-CNT > 64
              MOVE 64 TO RS-CNT
           END-IF
           MOVE 0 TO RS-MCP-COUNT
           PERFORM VARYING RS-I FROM 1 BY 1 UNTIL RS-I > RS-CNT
              CALL "JSON-ARRAY-AT" USING RS-CHILD RS-I RS-ITEM
              CALL "JSON-GET-STRING" USING RS-ITEM RS-STR
                1048576 RS-STRLEN RS-JERR
              IF RS-JERR = SPACES AND RS-STRLEN <= 256
                 ADD 1 TO RS-MCP-COUNT
                 MOVE RS-STRLEN TO RS-MC-LEN(RS-MCP-COUNT)
                 IF RS-STRLEN > 0
                    MOVE RS-STR(1:RS-STRLEN)
                      TO RS-MC-TEXT(RS-MCP-COUNT)(1:RS-STRLEN)
                 END-IF
              END-IF
           END-PERFORM.

       RS-EXTRACT-TOOLS.
           CALL "JSON-ARRAY-COUNT" USING RS-CHILD RS-CNT
           IF RS-CNT > 64
              MOVE 64 TO RS-CNT
           END-IF
           MOVE 0 TO RS-TOOLS-COUNT
           PERFORM VARYING RS-I FROM 1 BY 1 UNTIL RS-I > RS-CNT
              CALL "JSON-ARRAY-AT" USING RS-CHILD RS-I RS-ITEM
              CALL "JSON-GET-STRING" USING RS-ITEM RS-STR
                1048576 RS-STRLEN RS-JERR
              IF RS-JERR = SPACES AND RS-STRLEN <= 256
                 ADD 1 TO RS-TOOLS-COUNT
                 MOVE RS-STRLEN TO RS-TL-LEN(RS-TOOLS-COUNT)
                 IF RS-STRLEN > 0
                    MOVE RS-STR(1:RS-STRLEN)
                      TO RS-TL-TEXT(RS-TOOLS-COUNT)(1:RS-STRLEN)
                 END-IF
              END-IF
           END-PERFORM.

       RS-EXTRACT-VIEW-LEAD.
           MOVE 0 TO RS-VIEW-READ-COUNT RS-VIEW-WRITE-COUNT
           MOVE 60 TO RS-VIEW-TIMEOUT
           MOVE 16384 TO RS-VIEW-MAXOUT
           MOVE RS-CHILD TO RS-CHILD2
           MOVE "read" TO RS-KEY
           MOVE 4 TO RS-KEYLEN
           CALL "JSON-FIND" USING RS-CHILD2 RS-KEY RS-KEYLEN RS-ITEM
           IF RS-ITEM > 0
              PERFORM RS-VIEW-READS-FROM-ITEM
           END-IF
           MOVE "write" TO RS-KEY
           MOVE 5 TO RS-KEYLEN
           CALL "JSON-FIND" USING RS-CHILD2 RS-KEY RS-KEYLEN RS-ITEM
           IF RS-ITEM > 0
              PERFORM RS-VIEW-WRITES-FROM-ITEM
           END-IF
           MOVE "timeout_seconds" TO RS-KEY
           MOVE 15 TO RS-KEYLEN
           CALL "JSON-FIND" USING RS-CHILD2 RS-KEY RS-KEYLEN RS-ITEM
           IF RS-ITEM > 0
              CALL "JSON-GET-INT" USING RS-ITEM RS-VAL RS-OK
              IF RS-OK = 1
                 MOVE RS-VAL TO RS-VIEW-TIMEOUT
              END-IF
           END-IF
           MOVE "max_output_bytes" TO RS-KEY
           MOVE 16 TO RS-KEYLEN
           CALL "JSON-FIND" USING RS-CHILD2 RS-KEY RS-KEYLEN RS-ITEM
           IF RS-ITEM > 0
              CALL "JSON-GET-INT" USING RS-ITEM RS-VAL RS-OK
              IF RS-OK = 1
                 MOVE RS-VAL TO RS-VIEW-MAXOUT
              END-IF
           END-IF.

       RS-VIEW-READS-FROM-ITEM.
           CALL "JSON-ARRAY-COUNT" USING RS-ITEM RS-CNT
           IF RS-CNT > 32
              MOVE 32 TO RS-CNT
           END-IF
           MOVE 0 TO RS-VIEW-READ-COUNT
           PERFORM VARYING RS-I FROM 1 BY 1 UNTIL RS-I > RS-CNT
              CALL "JSON-ARRAY-AT" USING RS-ITEM RS-I RS-CHILD
              CALL "JSON-GET-STRING" USING RS-CHILD RS-STR
                1048576 RS-STRLEN RS-JERR
              IF RS-JERR = SPACES AND RS-STRLEN <= 4096
                 ADD 1 TO RS-VIEW-READ-COUNT
                 MOVE RS-STRLEN TO RS-VR-LEN(RS-VIEW-READ-COUNT)
                 IF RS-STRLEN > 0
                    MOVE RS-STR(1:RS-STRLEN)
                      TO RS-VR-TEXT(RS-VIEW-READ-COUNT)
                        (1:RS-STRLEN)
                 END-IF
              END-IF
           END-PERFORM.

       RS-VIEW-WRITES-FROM-ITEM.
           CALL "JSON-ARRAY-COUNT" USING RS-ITEM RS-CNT
           IF RS-CNT > 32
              MOVE 32 TO RS-CNT
           END-IF
           MOVE 0 TO RS-VIEW-WRITE-COUNT
           PERFORM VARYING RS-I FROM 1 BY 1 UNTIL RS-I > RS-CNT
              CALL "JSON-ARRAY-AT" USING RS-ITEM RS-I RS-CHILD
              CALL "JSON-GET-STRING" USING RS-CHILD RS-STR
                1048576 RS-STRLEN RS-JERR
              IF RS-JERR = SPACES AND RS-STRLEN <= 4096
                 ADD 1 TO RS-VIEW-WRITE-COUNT
                 MOVE RS-STRLEN TO RS-VW-LEN(RS-VIEW-WRITE-COUNT)
                 IF RS-STRLEN > 0
                    MOVE RS-STR(1:RS-STRLEN)
                      TO RS-VW-TEXT(RS-VIEW-WRITE-COUNT)
                        (1:RS-STRLEN)
                 END-IF
              END-IF
           END-PERFORM.

       RS-EXTRACT-LIMITS-LEAD.
           MOVE "limits" TO RS-KEY
           MOVE 6 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD <= 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING RS-CHILD RS-TYPE
           IF RS-TYPE NOT = 1
              EXIT PARAGRAPH
           END-IF
           MOVE RS-CHILD TO RS-CHILD2
           MOVE "max_requests" TO RS-KEY
           MOVE 12 TO RS-KEYLEN
           CALL "JSON-FIND" USING RS-CHILD2 RS-KEY RS-KEYLEN RS-ITEM
           IF RS-ITEM > 0
              CALL "JSON-GET-INT" USING RS-ITEM RS-VAL RS-OK
              IF RS-OK = 1
                 MOVE RS-VAL TO RS-LIM-REQ
              END-IF
           END-IF
           MOVE "max_tool_calls" TO RS-KEY
           MOVE 14 TO RS-KEYLEN
           CALL "JSON-FIND" USING RS-CHILD2 RS-KEY RS-KEYLEN RS-ITEM
           IF RS-ITEM > 0
              CALL "JSON-GET-INT" USING RS-ITEM RS-VAL RS-OK
              IF RS-OK = 1
                 MOVE RS-VAL TO RS-LIM-TOOL
              END-IF
           END-IF
           MOVE "max_wall_seconds" TO RS-KEY
           MOVE 16 TO RS-KEYLEN
           CALL "JSON-FIND" USING RS-CHILD2 RS-KEY RS-KEYLEN RS-ITEM
           IF RS-ITEM > 0
              CALL "JSON-GET-INT" USING RS-ITEM RS-VAL RS-OK
              IF RS-OK = 1
                 MOVE RS-VAL TO RS-LIM-WALL
              END-IF
           END-IF
           MOVE "max_subagent_requests" TO RS-KEY
           MOVE 21 TO RS-KEYLEN
           CALL "JSON-FIND" USING RS-CHILD2 RS-KEY RS-KEYLEN RS-ITEM
           IF RS-ITEM > 0
              CALL "JSON-GET-INT" USING RS-ITEM RS-VAL RS-OK
              IF RS-OK = 1
                 MOVE RS-VAL TO RS-LIM-SUBREQ
              END-IF
           END-IF
           MOVE "max_searches" TO RS-KEY
           MOVE 12 TO RS-KEYLEN
           CALL "JSON-FIND" USING RS-CHILD2 RS-KEY RS-KEYLEN RS-ITEM
           IF RS-ITEM > 0
              CALL "JSON-GET-INT" USING RS-ITEM RS-VAL RS-OK
              IF RS-OK = 1
                 MOVE RS-VAL TO RS-LIM-SEARCH
              END-IF
           END-IF
           MOVE "max_subagent_concurrency" TO RS-KEY
           MOVE 24 TO RS-KEYLEN
           CALL "JSON-FIND" USING RS-CHILD2 RS-KEY RS-KEYLEN RS-ITEM
           IF RS-ITEM > 0
              CALL "JSON-GET-INT" USING RS-ITEM RS-VAL RS-OK
              IF RS-OK = 1
                 MOVE RS-VAL TO RS-LIM-CONC
              END-IF
           END-IF.

       RS-EXTRACT-STOP-LEAD.
           MOVE "stop" TO RS-KEY
           MOVE 4 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD <= 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING RS-CHILD RS-TYPE
           IF RS-TYPE NOT = 1
              EXIT PARAGRAPH
           END-IF
           MOVE RS-CHILD TO RS-CHILD2
           MOVE "warn_usd" TO RS-KEY
           MOVE 8 TO RS-KEYLEN
           CALL "JSON-FIND" USING RS-CHILD2 RS-KEY RS-KEYLEN RS-ITEM
           IF RS-ITEM > 0
              CALL "JSON-GET-STRING" USING RS-ITEM RS-STR
                1048576 RS-STRLEN RS-JERR
              IF RS-JERR = SPACES AND RS-STRLEN <= 64
                 MOVE RS-STRLEN TO RS-STOP-WARNLEN
                 MOVE RS-STR(1:RS-STRLEN)
                   TO RS-STOP-WARN(1:RS-STRLEN)
              END-IF
           END-IF
           MOVE "stop_usd" TO RS-KEY
           MOVE 8 TO RS-KEYLEN
           CALL "JSON-FIND" USING RS-CHILD2 RS-KEY RS-KEYLEN RS-ITEM
           IF RS-ITEM > 0
              CALL "JSON-GET-STRING" USING RS-ITEM RS-STR
                1048576 RS-STRLEN RS-JERR
              IF RS-JERR = SPACES AND RS-STRLEN <= 64
                 MOVE RS-STRLEN TO RS-STOP-USDLEN
                 MOVE RS-STR(1:RS-STRLEN)
                   TO RS-STOP-USD(1:RS-STRLEN)
              END-IF
           END-IF.

       RS-FIND.
           CALL "JSON-FIND" USING RS-ROOT RS-KEY RS-KEYLEN RS-CHILD
           EXIT.

       RS-VALIDATE-ROLE.
           IF RS-PREF-PRESENT = 1
              MOVE 0 TO RS-OK
              PERFORM VARYING RS-I FROM 1 BY 1
                 UNTIL RS-I > RS-ROUTE-COUNT OR RS-OK = 1
                 IF RS-RT-LEN(RS-I) = RS-PREF-LEN AND
                    RS-RT-TEXT(RS-I)(1:RS-PREF-LEN) =
                    RS-PREF(1:RS-PREF-LEN)
                    MOVE 1 TO RS-OK
                 END-IF
              END-PERFORM
              IF RS-OK = 0
                 MOVE 1 TO RS-FAIL
                 MOVE SPACES TO RS-ERR
                 STRING 'role "' RS-NAME(1:RS-NAMELEN)
                   '": "preferred_model" names "'
                   RS-PREF(1:RS-PREF-LEN)
                   '", which is not one of its routes'
                   DELIMITED BY SIZE INTO RS-ERR
                 END-STRING
                 EXIT PARAGRAPH
              END-IF
           END-IF
           PERFORM VARYING RS-I FROM 1 BY 1
              UNTIL RS-I > RS-DEL-COUNT OR RS-FAIL = 1
              MOVE "delegate_roles" TO RS-KEY2
              MOVE 14 TO RS-KEY2LEN
              MOVE RS-DL-TEXT(RS-I)(1:RS-DL-LEN(RS-I))
                TO RS-STR(1:RS-DL-LEN(RS-I))
              MOVE RS-DL-LEN(RS-I) TO RS-STRLEN
              CALL "ROLE-CHECK-NAME" USING RS-KEY2 RS-KEY2LEN
                RS-STR RS-STRLEN RS-ERR
              IF RS-ERR NOT = SPACES
                 MOVE 1 TO RS-FAIL
                 MOVE SPACES TO RS-LIT
                 STRING 'role "' RS-NAME(1:RS-NAMELEN) '": '
                   RS-ERR DELIMITED BY SIZE INTO RS-LIT
                 END-STRING
                 MOVE RS-LIT TO RS-ERR
              END-IF
           END-PERFORM
           IF RS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING RS-I FROM 1 BY 1
              UNTIL RS-I > RS-ALLOW-COUNT OR RS-FAIL = 1
              PERFORM RS-VALIDATE-ALLOW-ENTRY
           END-PERFORM
           IF RS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
      * Fail closed on features that the lead loop does not implement.
           IF RS-WEB = 1
              MOVE 1 TO RS-FAIL
              MOVE "not_ported: web subagents are not supported"
                TO RS-ERR
              EXIT PARAGRAPH
           END-IF
           IF RS-SEARCH-PRESENT = 1
              MOVE 1 TO RS-FAIL
              MOVE "not_ported: search subagents are not supported"
                TO RS-ERR
              EXIT PARAGRAPH
           END-IF
           IF RS-CLARIFY = 1
              MOVE 1 TO RS-FAIL
              MOVE "not_ported: clarify is not supported" TO RS-ERR
              EXIT PARAGRAPH
           END-IF
           IF RS-MCP-COUNT > 0
              MOVE 1 TO RS-FAIL
              MOVE "not_ported: MCP servers are not supported"
                TO RS-ERR
              EXIT PARAGRAPH
           END-IF
           IF RS-TOOLS-COUNT > 0
              MOVE 1 TO RS-FAIL
              MOVE "not_ported: custom tools are not supported"
                TO RS-ERR
              EXIT PARAGRAPH
           END-IF.

       RS-VALIDATE-ALLOW-ENTRY.
           MOVE SPACES TO RS-STR
           IF RS-AL-LEN(RS-I) > 0
              MOVE RS-AL-TEXT(RS-I)(1:RS-AL-LEN(RS-I))
                TO RS-STR(1:RS-AL-LEN(RS-I))
           END-IF
           MOVE RS-AL-LEN(RS-I) TO RS-STRLEN
           MOVE 0 TO EV-COLON
           PERFORM VARYING RS-J FROM RS-STRLEN BY -1
              UNTIL RS-J < 1 OR EV-COLON > 0
              IF RS-STR(RS-J:1) = ":"
                 MOVE RS-J TO EV-COLON
              END-IF
           END-PERFORM
           IF EV-COLON = 0
              MOVE 1 TO RS-FAIL
              MOVE SPACES TO RS-ERR
              STRING 'role "' RS-NAME(1:RS-NAMELEN)
                '": allow_project_roles entry "'
                RS-STR(1:RS-STRLEN)
                '" must be scoped to a project directory '
                '("/absolute/project/dir:role")'
                DELIMITED BY SIZE INTO RS-ERR
              END-STRING
              EXIT PARAGRAPH
           END-IF
           COMPUTE EV-OPTIN-DIRLEN = EV-COLON - 1
           IF EV-OPTIN-DIRLEN < 1 OR RS-STR(1:1) NOT = "/"
              MOVE 1 TO RS-FAIL
              MOVE SPACES TO RS-ERR
              STRING 'role "' RS-NAME(1:RS-NAMELEN)
                '": allow_project_roles entry "'
                RS-STR(1:RS-STRLEN)
                '" must begin with an absolute project directory path'
                DELIMITED BY SIZE INTO RS-ERR
              END-STRING
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO RS-BOOL
           PERFORM VARYING RS-J FROM 1 BY 1
              UNTIL RS-J > EV-OPTIN-DIRLEN
              MOVE RS-STR(RS-J:1) TO KS-CH
              MOVE FUNCTION ORD(KS-CH) TO KS-ORD
              SUBTRACT 1 FROM KS-ORD
              IF KS-ORD < 32 OR KS-ORD = 127
                 MOVE 1 TO RS-BOOL
              END-IF
           END-PERFORM
           IF RS-BOOL = 1
              MOVE 1 TO RS-FAIL
              MOVE SPACES TO RS-ERR
              STRING 'role "' RS-NAME(1:RS-NAMELEN)
                '": allow_project_roles entry "'
                RS-STR(1:RS-STRLEN)
                '" must begin with an absolute project directory path'
                DELIMITED BY SIZE INTO RS-ERR
              END-STRING
              EXIT PARAGRAPH
           END-IF
           COMPUTE EV-OPTIN-NAMELEN = RS-STRLEN - EV-COLON
           MOVE SPACES TO EV-OPTIN-NAME
           IF EV-OPTIN-NAMELEN > 0
              MOVE RS-STR(EV-COLON + 1:EV-OPTIN-NAMELEN)
                TO EV-OPTIN-NAME(1:EV-OPTIN-NAMELEN)
           END-IF
           MOVE "allow_project_roles" TO RS-KEY2
           MOVE 19 TO RS-KEY2LEN
           CALL "ROLE-CHECK-NAME" USING RS-KEY2 RS-KEY2LEN
             EV-OPTIN-NAME EV-OPTIN-NAMELEN RS-ERR
           IF RS-ERR NOT = SPACES
              MOVE 1 TO RS-FAIL
              MOVE SPACES TO RS-LIT
              STRING 'role "' RS-NAME(1:RS-NAMELEN) '": '
                RS-ERR DELIMITED BY SIZE INTO RS-LIT
              END-STRING
              MOVE RS-LIT TO RS-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO RS-OK
           PERFORM VARYING RS-J FROM 1 BY 1
              UNTIL RS-J > RS-DEL-COUNT OR RS-OK = 1
              IF RS-DL-LEN(RS-J) = EV-OPTIN-NAMELEN AND
                 RS-DL-TEXT(RS-J)(1:EV-OPTIN-NAMELEN) =
                 EV-OPTIN-NAME(1:EV-OPTIN-NAMELEN)
                 MOVE 1 TO RS-OK
              END-IF
           END-PERFORM
           IF RS-OK = 0
              MOVE 1 TO RS-FAIL
              MOVE SPACES TO RS-ERR
              STRING 'role "' RS-NAME(1:RS-NAMELEN)
                '": "allow_project_roles" contains "'
                RS-STR(1:RS-STRLEN)
                '", whose role "' EV-OPTIN-NAME(1:EV-OPTIN-NAMELEN)
                '" is not in "delegate_roles"'
                DELIMITED BY SIZE INTO RS-ERR
              END-STRING
           END-IF.

       RS-SELECT-ROUTE.
           IF RS-ROUTE-COUNT = 0 AND RS-PREF-PRESENT = 0
              MOVE 1 TO RS-FAIL
              MOVE SPACES TO RS-ERR
              STRING 'role "' RS-NAME(1:RS-NAMELEN)
                '" doesn''t name any routes'
                DELIMITED BY SIZE INTO RS-ERR
              END-STRING
              EXIT PARAGRAPH
           END-IF
           IF RS-ROUTE-INLEN > 0
              MOVE 0 TO RS-OK
              PERFORM VARYING RS-I FROM 1 BY 1
                 UNTIL RS-I > RS-ROUTE-COUNT OR RS-OK = 1
                 IF RS-RT-LEN(RS-I) = RS-ROUTE-INLEN AND
                    RS-RT-TEXT(RS-I)(1:RS-ROUTE-INLEN) =
                    RS-ROUTE-IN(1:RS-ROUTE-INLEN)
                    MOVE 1 TO RS-OK
                 END-IF
              END-PERFORM
              IF RS-OK = 0
                 PERFORM RS-ROUTE-SUGGEST
                 IF RS-SUGGEST-LIMIT = 1
                    MOVE 1 TO RS-FAIL
                    MOVE "resource_limit: too many route candidates"
                      TO RS-ERR
                    EXIT PARAGRAPH
                 END-IF
                 MOVE 1 TO RS-FAIL
                 MOVE SPACES TO RS-ERR
                 MOVE 1 TO RS-N
                 STRING 'role "' RS-NAME(1:RS-NAMELEN)
                   '" doesn''t allow route "'
                   RS-ROUTE-IN(1:RS-ROUTE-INLEN)
                   '"; allowed routes: '
                   DELIMITED BY SIZE INTO RS-ERR
                   WITH POINTER RS-N
                 END-STRING
                 PERFORM VARYING RS-I FROM 1 BY 1
                    UNTIL RS-I > RS-ROUTE-COUNT
                    IF RS-I > 1
                       STRING ", " DELIMITED BY SIZE
                         INTO RS-ERR WITH POINTER RS-N
                       END-STRING
                    END-IF
                    STRING RS-RT-TEXT(RS-I)(1:RS-RT-LEN(RS-I))
                      DELIMITED BY SIZE INTO RS-ERR
                      WITH POINTER RS-N
                    END-STRING
                 END-PERFORM
                 IF RS-SUGGEST-PRESENT = 1
                    STRING '; did you mean "'
                      RS-SUGGEST(1:RS-SUGGESTLEN) '"?'
                      DELIMITED BY SIZE INTO RS-ERR
                      WITH POINTER RS-N
                    END-STRING
                 END-IF
                 EXIT PARAGRAPH
              END-IF
              MOVE RS-ROUTE-INLEN TO RS-ROUTE-NAMELEN
              MOVE RS-ROUTE-IN(1:RS-ROUTE-INLEN)
                TO RS-ROUTE-NAME(1:RS-ROUTE-INLEN)
           ELSE
              IF RS-PREF-PRESENT = 1
                 MOVE RS-PREF-LEN TO RS-ROUTE-NAMELEN
                 MOVE RS-PREF(1:RS-PREF-LEN)
                   TO RS-ROUTE-NAME(1:RS-PREF-LEN)
              ELSE
                 MOVE RS-RT-LEN(1) TO RS-ROUTE-NAMELEN
                 MOVE RS-RT-TEXT(1)(1:RS-RT-LEN(1))
                   TO RS-ROUTE-NAME(1:RS-RT-LEN(1))
              END-IF
           END-IF
      * Validate explicit subagents entries against routes.
           IF RS-SUB-PRESENT = 1
              PERFORM VARYING RS-I FROM 1 BY 1
                 UNTIL RS-I > RS-SUB-COUNT OR RS-FAIL = 1
                 MOVE 0 TO RS-OK
                 PERFORM VARYING RS-J FROM 1 BY 1
                    UNTIL RS-J > RS-ROUTE-COUNT OR RS-OK = 1
                    IF RS-RT-LEN(RS-J) = RS-SB-LEN(RS-I) AND
                       RS-RT-TEXT(RS-J)(1:RS-RT-LEN(RS-J)) =
                       RS-SB-TEXT(RS-I)(1:RS-SB-LEN(RS-I))
                       MOVE 1 TO RS-OK
                    END-IF
                 END-PERFORM
                 IF RS-OK = 0
                    MOVE 1 TO RS-FAIL
                    MOVE SPACES TO RS-ERR
                    STRING 'role "' RS-NAME(1:RS-NAMELEN)
                      '": "subagents" contains "'
                      RS-SB-TEXT(RS-I)(1:RS-SB-LEN(RS-I))
                      '", which is not one of its routes'
                      DELIMITED BY SIZE INTO RS-ERR
                    END-STRING
                 END-IF
              END-PERFORM
           END-IF.

       RS-ROUTE-SUGGEST.
           MOVE 0 TO RS-SUGGEST-PRESENT RS-SUGGEST-LIMIT
           MOVE SPACES TO RS-SUGGEST
           MOVE 0 TO RS-SUGGESTLEN
           MOVE RS-ROUTE-IN(1:RS-ROUTE-INLEN) TO RS-Q(1:RS-ROUTE-INLEN)
           MOVE RS-ROUTE-INLEN TO RS-QLEN
           PERFORM RS-TRIM-Q
           IF RS-QLEN = 0
              EXIT PARAGRAPH
           END-IF
           PERFORM RS-Q-LOWER
           MOVE 0 TO RS-CAND-COUNT
           PERFORM VARYING RS-I FROM 1 BY 1
              UNTIL RS-I > RS-ROUTE-COUNT
              ADD 1 TO RS-CAND-COUNT
              MOVE RS-RT-LEN(RS-I) TO RS-CAND-LEN(RS-CAND-COUNT)
              IF RS-RT-LEN(RS-I) > 0
                 MOVE RS-RT-TEXT(RS-I)(1:RS-RT-LEN(RS-I))
                   TO RS-CAND-TEXT(RS-CAND-COUNT)
                     (1:RS-RT-LEN(RS-I))
              END-IF
           END-PERFORM
      * Include other readable route files as candidates.
           PERFORM RS-COLLECT-CONFIGURED-ROUTES
           PERFORM RS-SUGGEST-PREFIX
           IF RS-SUGGEST-PRESENT = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM RS-SUGGEST-TOKEN
           IF RS-SUGGEST-PRESENT = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM RS-SUGGEST-NEAR.

       RS-TRIM-Q.
           PERFORM VARYING RS-I FROM RS-QLEN BY -1
              UNTIL RS-I < 1
              IF RS-Q(RS-I:1) NOT = SPACE
                 MOVE RS-I TO RS-QLEN
                 EXIT PERFORM
              END-IF
           END-PERFORM
           MOVE SPACES TO RS-STR
           IF RS-QLEN > 0
              MOVE RS-Q(1:RS-QLEN) TO RS-STR(1:RS-QLEN)
           END-IF
           MOVE RS-QLEN TO RS-STRLEN
           MOVE SPACES TO RS-Q
           IF RS-STRLEN > 0
              MOVE RS-STR(1:RS-STRLEN) TO RS-Q(1:RS-STRLEN)
           END-IF
           MOVE RS-STRLEN TO RS-QLEN.

       RS-Q-LOWER.
           PERFORM VARYING RS-I FROM 1 BY 1 UNTIL RS-I > RS-QLEN
              MOVE RS-Q(RS-I:1) TO RS-QCH
              MOVE FUNCTION ORD(RS-QCH) TO RS-QORD
              IF RS-QORD >= 66 AND RS-QORD <= 91
                 COMPUTE RS-QORD = RS-QORD + 32
                 MOVE FUNCTION CHAR(RS-QORD) TO RS-QCH
                 MOVE RS-QCH TO RS-Q(RS-I:1)
              END-IF
           END-PERFORM.

       RS-COLLECT-CONFIGURED-ROUTES.
           IF RS-CONFIGLEN + 8 > 4096
              EXIT PARAGRAPH
           END-IF
           MOVE RS-CONFIG(1:RS-CONFIGLEN)
             TO KS-DIR(1:RS-CONFIGLEN)
           MOVE "/routes" TO KS-DIR(RS-CONFIGLEN + 1:7)
           COMPUTE KS-DIRLEN = RS-CONFIGLEN + 7
           CALL "sp_list_dir" USING KS-DIR KS-DIRLEN KS-BUF
             KS-BUFMAX KS-BUFLEN KS-COUNT RETURNING KS-RC
           IF KS-RC NOT = 0
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO KS-OFF
           PERFORM UNTIL KS-OFF > KS-BUFLEN
              MOVE KS-BUF(KS-OFF:1) TO KS-TYPE
              ADD 1 TO KS-OFF
              MOVE 0 TO KS-NAMELEN
              PERFORM UNTIL KS-OFF > KS-BUFLEN OR
                 KS-BUF(KS-OFF:1) = X"00"
                 IF KS-NAMELEN < 1024
                    ADD 1 TO KS-NAMELEN
                    MOVE KS-BUF(KS-OFF:1) TO KS-NAME(KS-NAMELEN:1)
                 END-IF
                 ADD 1 TO KS-OFF
              END-PERFORM
              IF KS-OFF <= KS-BUFLEN
                 ADD 1 TO KS-OFF
              END-IF
              MOVE 0 TO KS-DOTPOS KS-HAS-EXT
              PERFORM VARYING KS-I FROM KS-NAMELEN BY -1
                 UNTIL KS-I < 1 OR KS-DOTPOS > 0
                 IF KS-NAME(KS-I:1) = "."
                    MOVE KS-I TO KS-DOTPOS
                 END-IF
              END-PERFORM
              IF KS-DOTPOS > 1
                 COMPUTE KS-EXTLEN = KS-NAMELEN - KS-DOTPOS
                 IF KS-EXTLEN = 4
                    MOVE KS-NAME(KS-DOTPOS + 1:4) TO KS-EXT(1:4)
                    IF KS-EXT(1:4) = "json"
                       COMPUTE KS-STEMLEN = KS-DOTPOS - 1
                       MOVE SPACES TO KS-STEM
                       MOVE KS-NAME(1:KS-STEMLEN)
                         TO KS-STEM(1:KS-STEMLEN)
                       IF KS-STEMLEN > 0
                          MOVE 0 TO RS-OK
                          PERFORM VARYING RS-J FROM 1 BY 1
                             UNTIL RS-J > RS-CAND-COUNT OR RS-OK = 1
                             IF RS-CAND-LEN(RS-J) = KS-STEMLEN AND
                                RS-CAND-TEXT(RS-J)
                                  (1:KS-STEMLEN) =
                                  KS-STEM(1:KS-STEMLEN)
                                MOVE 1 TO RS-OK
                             END-IF
                          END-PERFORM
                          IF RS-OK = 0
                             IF RS-CAND-COUNT < 128
                                ADD 1 TO RS-CAND-COUNT
                                MOVE KS-STEMLEN TO
                                  RS-CAND-LEN(RS-CAND-COUNT)
                                MOVE KS-STEM(1:KS-STEMLEN) TO
                                  RS-CAND-TEXT(RS-CAND-COUNT)
                                    (1:KS-STEMLEN)
                             ELSE
                                MOVE 1 TO RS-SUGGEST-LIMIT
                             END-IF
                          END-IF
                       END-IF
                    END-IF
                 END-IF
              END-IF
           END-PERFORM.

       RS-SUGGEST-PREFIX.
           MOVE 0 TO RS-MATCH-COUNT
           PERFORM VARYING RS-I FROM 1 BY 1
              UNTIL RS-I > RS-CAND-COUNT
              MOVE RS-CAND-TEXT(RS-I)(1:RS-CAND-LEN(RS-I))
                TO RS-STR(1:RS-CAND-LEN(RS-I))
              MOVE RS-CAND-LEN(RS-I) TO RS-STRLEN
              MOVE SPACES TO RS-TOK
              MOVE RS-STRLEN TO RS-TOKLEN
              MOVE RS-STR(1:RS-STRLEN) TO RS-TOK(1:RS-STRLEN)
              PERFORM RS-TOK-LOWER
              IF RS-TOKLEN >= RS-QLEN
                 IF RS-TOK(1:RS-QLEN) = RS-Q(1:RS-QLEN)
                    ADD 1 TO RS-MATCH-COUNT
                    MOVE RS-CAND-LEN(RS-I) TO RS-MATCH-ONLYLEN
                    MOVE RS-CAND-TEXT(RS-I)(1:RS-CAND-LEN(RS-I))
                      TO RS-MATCH-ONLY(1:RS-CAND-LEN(RS-I))
                 END-IF
              END-IF
           END-PERFORM
           IF RS-MATCH-COUNT = 1
              MOVE 1 TO RS-SUGGEST-PRESENT
              MOVE RS-MATCH-ONLYLEN TO RS-SUGGESTLEN
              MOVE RS-MATCH-ONLY(1:RS-MATCH-ONLYLEN)
                TO RS-SUGGEST(1:RS-MATCH-ONLYLEN)
           END-IF.

       RS-TOK-LOWER.
           PERFORM VARYING RS-J FROM 1 BY 1 UNTIL RS-J > RS-TOKLEN
              MOVE RS-TOK(RS-J:1) TO RS-QCH
              MOVE FUNCTION ORD(RS-QCH) TO RS-QORD
              IF RS-QORD >= 66 AND RS-QORD <= 91
                 COMPUTE RS-QORD = RS-QORD + 32
                 MOVE FUNCTION CHAR(RS-QORD) TO RS-QCH
                 MOVE RS-QCH TO RS-TOK(RS-J:1)
              END-IF
           END-PERFORM.

       RS-SUGGEST-TOKEN.
           MOVE 0 TO RS-MATCH-COUNT
           PERFORM VARYING RS-I FROM 1 BY 1
              UNTIL RS-I > RS-CAND-COUNT
              MOVE 0 TO RS-TOK-MATCH
              MOVE RS-CAND-TEXT(RS-I)(1:RS-CAND-LEN(RS-I))
                TO RS-STR(1:RS-CAND-LEN(RS-I))
              MOVE RS-CAND-LEN(RS-I) TO RS-STRLEN
              MOVE 1 TO RS-TOK-START
              PERFORM UNTIL RS-TOK-START > RS-STRLEN
                 MOVE RS-TOK-START TO RS-TOK-END
                 PERFORM UNTIL RS-TOK-END > RS-STRLEN OR
                    RS-STR(RS-TOK-END:1) = "-" OR
                    RS-STR(RS-TOK-END:1) = "_" OR
                    RS-STR(RS-TOK-END:1) = "/" OR
                    RS-STR(RS-TOK-END:1) = "."
                    ADD 1 TO RS-TOK-END
                 END-PERFORM
                 COMPUTE RS-TOKLEN = RS-TOK-END - RS-TOK-START
                 MOVE SPACES TO RS-TOK
                 IF RS-TOKLEN > 0
                    MOVE RS-STR(RS-TOK-START:RS-TOKLEN)
                      TO RS-TOK(1:RS-TOKLEN)
                 END-IF
                 PERFORM RS-TOK-LOWER
                 IF RS-TOKLEN >= RS-QLEN AND RS-QLEN > 0
                    IF RS-TOK(1:RS-QLEN) = RS-Q(1:RS-QLEN)
                       MOVE 1 TO RS-TOK-MATCH
                    END-IF
                 END-IF
                 MOVE RS-TOK-END TO RS-TOK-START
                 IF RS-TOK-START <= RS-STRLEN
                    ADD 1 TO RS-TOK-START
                 END-IF
              END-PERFORM
              IF RS-TOK-MATCH = 1
                 ADD 1 TO RS-MATCH-COUNT
                 MOVE RS-CAND-LEN(RS-I) TO RS-MATCH-ONLYLEN
                 MOVE RS-CAND-TEXT(RS-I)(1:RS-CAND-LEN(RS-I))
                   TO RS-MATCH-ONLY(1:RS-CAND-LEN(RS-I))
              END-IF
           END-PERFORM
           IF RS-MATCH-COUNT = 1
              MOVE 1 TO RS-SUGGEST-PRESENT
              MOVE RS-MATCH-ONLYLEN TO RS-SUGGESTLEN
              MOVE RS-MATCH-ONLY(1:RS-MATCH-ONLYLEN)
                TO RS-SUGGEST(1:RS-MATCH-ONLYLEN)
           END-IF.

       RS-SUGGEST-NEAR.
           MOVE 0 TO RS-MATCH-COUNT
           PERFORM VARYING RS-I FROM 1 BY 1
              UNTIL RS-I > RS-CAND-COUNT
              MOVE RS-CAND-TEXT(RS-I)(1:RS-CAND-LEN(RS-I))
                TO RS-STR(1:RS-CAND-LEN(RS-I))
              MOVE RS-CAND-LEN(RS-I) TO RS-STRLEN
              MOVE SPACES TO RS-LEV-A
              MOVE RS-STRLEN TO RS-LEV-ALEN
              IF RS-STRLEN > 0
                 MOVE RS-STR(1:RS-STRLEN)
                   TO RS-LEV-A(1:RS-STRLEN)
              END-IF
              PERFORM RS-LEV-LOWER-A
              MOVE SPACES TO RS-LEV-B
              MOVE RS-QLEN TO RS-LEV-BLEN
              IF RS-QLEN > 0
                 MOVE RS-Q(1:RS-QLEN) TO RS-LEV-B(1:RS-QLEN)
              END-IF
              PERFORM RS-LEVENSHTEIN
              IF RS-LEV-DIST <= 2
                 ADD 1 TO RS-MATCH-COUNT
                 MOVE RS-CAND-LEN(RS-I) TO RS-MATCH-ONLYLEN
                 MOVE RS-CAND-TEXT(RS-I)(1:RS-CAND-LEN(RS-I))
                   TO RS-MATCH-ONLY(1:RS-CAND-LEN(RS-I))
              END-IF
           END-PERFORM
           IF RS-MATCH-COUNT = 1
              MOVE 1 TO RS-SUGGEST-PRESENT
              MOVE RS-MATCH-ONLYLEN TO RS-SUGGESTLEN
              MOVE RS-MATCH-ONLY(1:RS-MATCH-ONLYLEN)
                TO RS-SUGGEST(1:RS-MATCH-ONLYLEN)
           END-IF.

       RS-LEV-LOWER-A.
           PERFORM VARYING RS-J FROM 1 BY 1 UNTIL RS-J > RS-LEV-ALEN
              MOVE RS-LEV-A(RS-J:1) TO RS-QCH
              MOVE FUNCTION ORD(RS-QCH) TO RS-QORD
              IF RS-QORD >= 66 AND RS-QORD <= 91
                 COMPUTE RS-QORD = RS-QORD + 32
                 MOVE FUNCTION CHAR(RS-QORD) TO RS-QCH
                 MOVE RS-QCH TO RS-LEV-A(RS-J:1)
              END-IF
           END-PERFORM.

       RS-LEVENSHTEIN.
           PERFORM VARYING RS-LEV-J FROM 1 BY 1
              UNTIL RS-LEV-J > RS-LEV-BLEN
              MOVE RS-LEV-J TO RS-LEV-PREV(RS-LEV-J + 1)
           END-PERFORM
           MOVE 0 TO RS-LEV-PREV(1)
           MOVE 0 TO RS-LEV-I
           PERFORM VARYING RS-LEV-I FROM 1 BY 1
              UNTIL RS-LEV-I > RS-LEV-ALEN
              MOVE RS-LEV-I TO RS-LEV-CUR(1)
              PERFORM VARYING RS-LEV-J FROM 1 BY 1
                 UNTIL RS-LEV-J > RS-LEV-BLEN
                 MOVE 1 TO RS-LEV-COST
                 IF RS-LEV-A(RS-LEV-I:1) = RS-LEV-B(RS-LEV-J:1)
                    MOVE 0 TO RS-LEV-COST
                 END-IF
                 COMPUTE RS-VAL = RS-LEV-PREV(RS-LEV-J + 1) + 1
                 COMPUTE RS-VAL2 = RS-LEV-CUR(RS-LEV-J) + 1
                 IF RS-VAL2 < RS-VAL
                    MOVE RS-VAL2 TO RS-VAL
                 END-IF
                 COMPUTE RS-VAL2 = RS-LEV-PREV(RS-LEV-J) +
                    RS-LEV-COST
                 IF RS-VAL2 < RS-VAL
                    MOVE RS-VAL2 TO RS-VAL
                 END-IF
                 MOVE RS-VAL TO RS-LEV-CUR(RS-LEV-J + 1)
              END-PERFORM
              PERFORM VARYING RS-LEV-J FROM 1 BY 1
                 UNTIL RS-LEV-J > RS-LEV-BLEN + 1
                 MOVE RS-LEV-CUR(RS-LEV-J)
                   TO RS-LEV-PREV(RS-LEV-J)
              END-PERFORM
           END-PERFORM
           MOVE RS-LEV-PREV(RS-LEV-BLEN + 1) TO RS-LEV-DIST.

       RS-APPEND-ERR.
           MOVE 0 TO RS-LITLEN
           PERFORM VARYING RS-AJ FROM 8192 BY -1
              UNTIL RS-AJ < 1
              IF RS-LIT(RS-AJ:1) NOT = SPACE
                 MOVE RS-AJ TO RS-LITLEN
                 EXIT PERFORM
              END-IF
           END-PERFORM
           MOVE 0 TO RS-N
           PERFORM VARYING RS-AJ FROM 512 BY -1 UNTIL RS-AJ < 1
              IF RS-ERR(RS-AJ:1) NOT = SPACE
                 MOVE RS-AJ TO RS-N
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF RS-N + RS-LITLEN > 512
              EXIT PARAGRAPH
           END-IF
           IF RS-LITLEN > 0
              MOVE RS-LIT(1:RS-LITLEN)
                TO RS-ERR(RS-N + 1:RS-LITLEN)
           END-IF
           MOVE 0 TO RS-LITLEN.

       RS-LOAD-CHOSEN-ROUTE.
           MOVE RS-ROUTE-NAME TO RM-NAME
           MOVE RS-ROUTE-NAMELEN TO RM-NAMELEN
           MOVE 1 TO RM-USE-EFFORT
           PERFORM RS-LOAD-ROUTE-META
           IF RM-ERRKIND NOT = 0
              MOVE 1 TO RS-FAIL
              MOVE RM-ERRTEXT(1:RM-ERRTEXTLEN) TO RS-ERR
              EXIT PARAGRAPH
           END-IF
           IF RM-CLAUDE-PRESENT = 1 OR
              (RM-BILLINGLEN NOT = 5 AND
               RM-BILLINGLEN NOT = 7)
              MOVE 1 TO RS-FAIL
              MOVE SPACES TO RS-ERR
              STRING 'not_ported: route "'
                RS-ROUTE-NAME(1:RS-ROUTE-NAMELEN)
                '" uses a subscription or Claude Code route'
                DELIMITED BY SIZE INTO RS-ERR
              END-STRING
              EXIT PARAGRAPH
           END-IF
           IF RM-BILLINGLEN = 5 AND RM-BILLING(1:5) = "local"
              CONTINUE
           ELSE
              IF RM-BILLINGLEN = 7 AND
                 RM-BILLING(1:7) = "metered"
                 CONTINUE
              ELSE
                 MOVE 1 TO RS-FAIL
                 MOVE SPACES TO RS-ERR
                 STRING 'not_ported: route "'
                   RS-ROUTE-NAME(1:RS-ROUTE-NAMELEN)
                   '" uses an unsupported billing mode'
                   DELIMITED BY SIZE INTO RS-ERR
                 END-STRING
                 EXIT PARAGRAPH
              END-IF
           END-IF
           MOVE RS-TMP-CANONLEN TO RS-ROUTE-CANONLEN
           IF RS-TMP-CANONLEN > 0
              MOVE RS-TMP-CANON(1:RS-TMP-CANONLEN)
                TO RS-ROUTE-CANON(1:RS-TMP-CANONLEN)
           END-IF
           MOVE RM-SPENDS-MONEY TO RS-CHOSEN-SPENDS.

       RS-LOAD-ROUTE-META.
           MOVE 0 TO RM-ERRKIND
           MOVE SPACES TO RM-ERRTEXT
           MOVE 0 TO RM-ERRTEXTLEN
           MOVE 0 TO RM-MODELLEN RM-BASELEN RM-BILLINGLEN
           MOVE 0 TO RM-GOODFOR-PRESENT RM-GOODFORLEN
           MOVE 0 TO RM-PRICE-PRESENT RM-EFFORTS-COUNT
           MOVE 0 TO RM-CRED-PRESENT RM-CREDLEN
           MOVE 0 TO RM-CLAUDE-PRESENT RM-CLAUDELEN
           MOVE 0 TO RM-CONTEXT-PRESENT RM-CONTEXT
           MOVE 0 TO RM-SHORTEN-PRESENT RM-SHORTEN
           MOVE 0 TO RM-STREAM RM-TIMEOUT RM-SPENDS-MONEY
           MOVE 0 TO RM-READY-STATE RM-READY-NOTELEN
           MOVE 0 TO RM-COST-LABELLEN RM-WORDSLEN
           MOVE 90 TO RM-TIMEOUT
           IF RM-NAMELEN < 1 OR RM-NAMELEN > 256
              MOVE 4 TO RM-ERRKIND
              MOVE "invalid route name" TO RM-ERRTEXT
              MOVE 18 TO RM-ERRTEXTLEN
              EXIT PARAGRAPH
           END-IF
           MOVE "route" TO RS-KEY2
           MOVE 5 TO RS-KEY2LEN
           CALL "ROLE-CHECK-NAME" USING RS-KEY2 RS-KEY2LEN
             RM-NAME RM-NAMELEN RS-ERR
           IF RS-ERR NOT = SPACES
              MOVE 4 TO RM-ERRKIND
              MOVE RS-ERR TO RM-ERRTEXT
              MOVE 0 TO RM-ERRTEXTLEN
              PERFORM VARYING RS-J FROM 512 BY -1
                 UNTIL RS-J < 1
                 IF RM-ERRTEXT(RS-J:1) NOT = SPACE
                    MOVE RS-J TO RM-ERRTEXTLEN
                    EXIT PERFORM
                 END-IF
              END-PERFORM
              EXIT PARAGRAPH
           END-IF
           IF RS-CONFIGLEN + 8 + RM-NAMELEN + 5 > 4096
              MOVE 2 TO RM-ERRKIND
              MOVE "route path too long" TO RM-ERRTEXT
              MOVE 19 TO RM-ERRTEXTLEN
              EXIT PARAGRAPH
           END-IF
           MOVE RS-CONFIG(1:RS-CONFIGLEN)
             TO RS-PATH(1:RS-CONFIGLEN)
           MOVE "/routes/" TO RS-PATH(RS-CONFIGLEN + 1:8)
           COMPUTE RS-N = RS-CONFIGLEN + 8
           MOVE RM-NAME(1:RM-NAMELEN)
             TO RS-PATH(RS-N + 1:RM-NAMELEN)
           COMPUTE RS-N = RS-N + RM-NAMELEN
           MOVE ".json" TO RS-PATH(RS-N + 1:5)
           COMPUTE RS-PATHLEN = RS-N + 5
           CALL "sp_read_file" USING RS-PATH RS-PATHLEN
             RS-ROUTE-RAW RS-MAX-JSON RS-ROUTE-RAWLEN
             RETURNING RS-RC
           IF RS-RC NOT = 0
              PERFORM RS-ROUTE-FILE-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO RS-TMP-CANONLEN
           MOVE SPACES TO RS-ERR
           IF RM-USE-EFFORT = 1 AND RS-EFFORT-PRESENT = 1
              CALL "CONFIG-ROUTE-PARSE-EFFORT" USING
                RS-ROUTE-RAW RS-ROUTE-RAWLEN
                RS-EFFORT RS-EFFORT-LEN
                RS-TMP-CANON RS-ROUTE-CANONMAX RS-TMP-CANONLEN
                RS-ERR
           ELSE
              CALL "CONFIG-ROUTE-PARSE-EFFORT" USING
                RS-ROUTE-RAW RS-ROUTE-RAWLEN
                RS-LIT 0
                RS-TMP-CANON RS-ROUTE-CANONMAX RS-TMP-CANONLEN
                RS-ERR
           END-IF
           IF RS-ERR NOT = SPACES
              MOVE 3 TO RM-ERRKIND
              MOVE SPACES TO RM-ERRTEXT
              PERFORM RS-SHORT-PATH
              STRING 'invalid_settings_file: route "'
                RM-NAME(1:RM-NAMELEN) '": '
                RS-SHORT(1:RS-SHORTLEN) ': ' RS-ERR
                DELIMITED BY SIZE INTO RM-ERRTEXT
              END-STRING
              MOVE 0 TO RM-ERRTEXTLEN
              PERFORM VARYING RS-J FROM 512 BY -1
                 UNTIL RS-J < 1
                 IF RM-ERRTEXT(RS-J:1) NOT = SPACE
                    MOVE RS-J TO RM-ERRTEXTLEN
                    EXIT PERFORM
                 END-IF
              END-PERFORM
              EXIT PARAGRAPH
           END-IF
           PERFORM RS-EXTRACT-ROUTE-META
           IF RS-FAIL = 1
              MOVE 3 TO RM-ERRKIND
              MOVE RS-ERR TO RM-ERRTEXT
              MOVE 0 TO RM-ERRTEXTLEN
              PERFORM VARYING RS-J FROM 512 BY -1
                 UNTIL RS-J < 1
                 IF RM-ERRTEXT(RS-J:1) NOT = SPACE
                    MOVE RS-J TO RM-ERRTEXTLEN
                    EXIT PERFORM
                 END-IF
              END-PERFORM
              MOVE 0 TO RS-FAIL
              EXIT PARAGRAPH
           END-IF
           EXIT.

       RS-ROUTE-FILE-ERR.
           MOVE SPACES TO RM-ERRTEXT
           MOVE 0 TO RM-ERRTEXTLEN
           PERFORM RS-SHORT-PATH
           IF RS-RC = 2
              MOVE 1 TO RM-ERRKIND
              STRING 'there is no route "' RM-NAME(1:RM-NAMELEN)
                '": no file ' RS-SHORT(1:RS-SHORTLEN)
                DELIMITED BY SIZE INTO RM-ERRTEXT
              END-STRING
           ELSE
              MOVE 2 TO RM-ERRKIND
              MOVE SPACES TO RM-ERRTEXT
              STRING 'route "' RM-NAME(1:RM-NAMELEN) '": '
                RS-SHORT(1:RS-SHORTLEN) ': '
                DELIMITED BY SIZE INTO RM-ERRTEXT
              END-STRING
              MOVE SPACES TO RS-LIT
              IF RS-RC = 13
                 MOVE "Permission denied (os error 13)"
                   TO RS-LIT
              ELSE
                 MOVE RS-RC TO RS-FMT-VAL
                 PERFORM RS-FMT-NUM
                 STRING "os error " RS-FMT-S(1:RS-FMT-SLEN)
                   DELIMITED BY SIZE INTO RS-LIT
                 END-STRING
              END-IF
              PERFORM RS-APPEND-TO-RMERR
           END-IF
           MOVE 0 TO RM-ERRTEXTLEN
           PERFORM VARYING RS-J FROM 512 BY -1 UNTIL RS-J < 1
              IF RM-ERRTEXT(RS-J:1) NOT = SPACE
                 MOVE RS-J TO RM-ERRTEXTLEN
                 EXIT PERFORM
              END-IF
           END-PERFORM.

       RS-APPEND-TO-RMERR.
           MOVE 0 TO RS-LITLEN
           PERFORM VARYING RS-AJ FROM 8192 BY -1 UNTIL RS-AJ < 1
              IF RS-LIT(RS-AJ:1) NOT = SPACE
                 MOVE RS-AJ TO RS-LITLEN
                 EXIT PERFORM
              END-IF
           END-PERFORM
           MOVE 0 TO RS-N
           PERFORM VARYING RS-AJ FROM 512 BY -1 UNTIL RS-AJ < 1
              IF RM-ERRTEXT(RS-AJ:1) NOT = SPACE
                 MOVE RS-AJ TO RS-N
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF RS-N + RS-LITLEN <= 512 AND RS-LITLEN > 0
              MOVE RS-LIT(1:RS-LITLEN)
                TO RM-ERRTEXT(RS-N + 1:RS-LITLEN)
           END-IF.

       RS-SHORT-PATH.
           MOVE SPACES TO RS-SHORT
           IF RS-PATHLEN > 0
              MOVE RS-PATH(1:RS-PATHLEN) TO RS-SHORT(1:RS-PATHLEN)
           END-IF
           MOVE RS-PATHLEN TO RS-SHORTLEN
           MOVE SPACES TO RS-HOME
           ACCEPT RS-HOME FROM ENVIRONMENT "HOME"
           MOVE 0 TO RS-HOMELEN
           PERFORM VARYING RS-J FROM 4096 BY -1 UNTIL RS-J < 1
              IF RS-HOME(RS-J:1) NOT = SPACE
                 MOVE RS-J TO RS-HOMELEN
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF RS-HOMELEN > 0 AND RS-PATHLEN >= RS-HOMELEN
              IF RS-PATH(1:RS-HOMELEN) = RS-HOME(1:RS-HOMELEN)
                 IF RS-PATHLEN = RS-HOMELEN
                    MOVE "~/" TO RS-SHORT
                    MOVE 2 TO RS-SHORTLEN
                 ELSE
                    IF RS-PATH(RS-HOMELEN + 1:1) = "/"
                       MOVE SPACES TO RS-SHORT
                       MOVE "~/" TO RS-SHORT
                       MOVE 2 TO RS-SHORTLEN
                       IF RS-PATHLEN > RS-HOMELEN + 1
                          COMPUTE RS-N =
                            RS-PATHLEN - RS-HOMELEN - 1
                          MOVE RS-PATH(RS-HOMELEN + 2:RS-N)
                            TO RS-SHORT(3:RS-N)
                          COMPUTE RS-SHORTLEN = RS-N + 2
                       END-IF
                    END-IF
                 END-IF
              END-IF
           END-IF.

       RS-EXTRACT-ROUTE-META.
           MOVE SPACES TO RS-JERR
           CALL "JSON-PARSE" USING RS-TMP-CANON RS-TMP-CANONLEN
             RS-ROOT RS-JERR RS-JERRPOS
           IF RS-ROOT = 0
              MOVE 1 TO RS-FAIL
              MOVE "invalid canonical route JSON" TO RS-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE "base_url" TO RS-KEY
           MOVE 8 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD > 0
              CALL "JSON-GET-STRING" USING RS-CHILD RS-STR
                1048576 RS-STRLEN RS-JERR
              IF RS-JERR = SPACES AND RS-STRLEN <= 4096
                 MOVE RS-STRLEN TO RM-BASELEN
                 IF RS-STRLEN > 0
                    MOVE RS-STR(1:RS-STRLEN)
                      TO RM-BASE(1:RS-STRLEN)
                 END-IF
              END-IF
           END-IF
           MOVE "model" TO RS-KEY
           MOVE 5 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD > 0
              CALL "JSON-GET-STRING" USING RS-CHILD RS-STR
                1048576 RS-STRLEN RS-JERR
              IF RS-JERR = SPACES AND RS-STRLEN <= 512
                 MOVE RS-STRLEN TO RM-MODELLEN
                 IF RS-STRLEN > 0
                    MOVE RS-STR(1:RS-STRLEN)
                      TO RM-MODEL(1:RS-STRLEN)
                 END-IF
              END-IF
           END-IF
           MOVE "billing" TO RS-KEY
           MOVE 7 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD > 0
              CALL "JSON-GET-STRING" USING RS-CHILD RS-STR
                1048576 RS-STRLEN RS-JERR
              IF RS-JERR = SPACES AND RS-STRLEN <= 16
                 MOVE RS-STRLEN TO RM-BILLINGLEN
                 IF RS-STRLEN > 0
                    MOVE RS-STR(1:RS-STRLEN)
                      TO RM-BILLING(1:RS-STRLEN)
                 END-IF
              END-IF
           END-IF
           MOVE "good_for" TO RS-KEY
           MOVE 8 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD > 0
              CALL "JSON-TYPE" USING RS-CHILD RS-TYPE
              IF RS-TYPE = 3
                 CALL "JSON-GET-STRING" USING RS-CHILD RS-STR
                   1048576 RS-STRLEN RS-JERR
                 IF RS-JERR = SPACES AND RS-STRLEN <= 1024
                    MOVE 1 TO RM-GOODFOR-PRESENT
                    MOVE RS-STRLEN TO RM-GOODFORLEN
                    IF RS-STRLEN > 0
                       MOVE RS-STR(1:RS-STRLEN)
                         TO RM-GOODFOR(1:RS-STRLEN)
                    END-IF
                 END-IF
              END-IF
           END-IF
           MOVE "price" TO RS-KEY
           MOVE 5 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD > 0
              CALL "JSON-TYPE" USING RS-CHILD RS-TYPE
              IF RS-TYPE NOT = 7
                 MOVE 1 TO RM-PRICE-PRESENT
              END-IF
           END-IF
           MOVE "efforts" TO RS-KEY
           MOVE 7 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD > 0
              CALL "JSON-ARRAY-COUNT" USING RS-CHILD RS-CNT
              IF RS-CNT > 64
                 MOVE 64 TO RS-CNT
              END-IF
              MOVE 0 TO RM-EFFORTS-COUNT
              PERFORM VARYING RS-I FROM 1 BY 1 UNTIL RS-I > RS-CNT
                 CALL "JSON-ARRAY-AT" USING RS-CHILD RS-I RS-ITEM
                 CALL "JSON-GET-STRING" USING RS-ITEM RS-STR
                   1048576 RS-STRLEN RS-JERR
                 IF RS-JERR = SPACES AND RS-STRLEN <= 64
                    ADD 1 TO RM-EFFORTS-COUNT
                    MOVE RS-STRLEN
                      TO RM-EF-LEN(RM-EFFORTS-COUNT)
                    IF RS-STRLEN > 0
                       MOVE RS-STR(1:RS-STRLEN)
                         TO RM-EF-TEXT(RM-EFFORTS-COUNT)
                           (1:RS-STRLEN)
                    END-IF
                 END-IF
              END-PERFORM
           END-IF
           MOVE "credential_file" TO RS-KEY
           MOVE 15 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD > 0
              CALL "JSON-TYPE" USING RS-CHILD RS-TYPE
              IF RS-TYPE = 3
                 CALL "JSON-GET-STRING" USING RS-CHILD RS-STR
                   1048576 RS-STRLEN RS-JERR
                 IF RS-JERR = SPACES AND RS-STRLEN <= 4096
                    MOVE 1 TO RM-CRED-PRESENT
                    MOVE RS-STRLEN TO RM-CREDLEN
                    IF RS-STRLEN > 0
                       MOVE RS-STR(1:RS-STRLEN)
                         TO RM-CRED(1:RS-STRLEN)
                    END-IF
                 END-IF
              END-IF
           END-IF
           MOVE "claude_code" TO RS-KEY
           MOVE 11 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD > 0
              CALL "JSON-TYPE" USING RS-CHILD RS-TYPE
              IF RS-TYPE = 3
                 MOVE 1 TO RM-CLAUDE-PRESENT
                 CALL "JSON-GET-STRING" USING RS-CHILD RS-STR
                   1048576 RS-STRLEN RS-JERR
                 IF RS-JERR = SPACES AND RS-STRLEN <= 4096
                    MOVE RS-STRLEN TO RM-CLAUDELEN
                    IF RS-STRLEN > 0
                       MOVE RS-STR(1:RS-STRLEN)
                         TO RM-CLAUDE(1:RS-STRLEN)
                    END-IF
                 END-IF
              END-IF
           END-IF
           MOVE "context_tokens" TO RS-KEY
           MOVE 14 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD > 0
              CALL "JSON-TYPE" USING RS-CHILD RS-TYPE
              IF RS-TYPE = 4
                 CALL "JSON-GET-INT" USING RS-CHILD RS-VAL RS-OK
                 IF RS-OK = 1
                    MOVE 1 TO RM-CONTEXT-PRESENT
                    MOVE RS-VAL TO RM-CONTEXT
                 END-IF
              END-IF
           END-IF
           MOVE "shorten_at" TO RS-KEY
           MOVE 10 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD > 0
              CALL "JSON-TYPE" USING RS-CHILD RS-TYPE
              IF RS-TYPE = 4
                 CALL "JSON-GET-INT" USING RS-CHILD RS-VAL RS-OK
                 IF RS-OK = 1
                    MOVE 1 TO RM-SHORTEN-PRESENT
                    MOVE RS-VAL TO RM-SHORTEN
                 END-IF
              END-IF
           END-IF
           MOVE "stream" TO RS-KEY
           MOVE 6 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD > 0
              CALL "JSON-GET-BOOL" USING RS-CHILD RS-VAL RS-OK
              IF RS-OK = 1
                 MOVE RS-VAL TO RM-STREAM
              END-IF
           END-IF
           MOVE "timeout_seconds" TO RS-KEY
           MOVE 15 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD > 0
              CALL "JSON-GET-INT" USING RS-CHILD RS-VAL RS-OK
              IF RS-OK = 1 AND RS-VAL > 0
                 MOVE RS-VAL TO RM-TIMEOUT
              END-IF
           END-IF
           PERFORM RS-IS-LOOPBACK
           IF RM-BILLINGLEN = 7 AND
              RM-BILLING(1:7) = "metered" AND KS-LOOPBACK = 0
              MOVE 1 TO RM-SPENDS-MONEY
           ELSE
              MOVE 0 TO RM-SPENDS-MONEY
           END-IF
           PERFORM RS-COST-LABEL
           PERFORM RS-ROUTE-READINESS.

       RS-COST-LABEL.
           MOVE SPACES TO RM-COST-LABEL
           MOVE 0 TO RM-COST-LABELLEN
           IF RM-BILLINGLEN = 5 AND RM-BILLING(1:5) = "local"
              MOVE "local" TO RM-COST-LABEL
              MOVE 5 TO RM-COST-LABELLEN
           ELSE
              IF RM-BILLINGLEN = 7 AND
                 RM-BILLING(1:7) = "metered"
                 MOVE "metered" TO RM-COST-LABEL
                 MOVE 7 TO RM-COST-LABELLEN
              ELSE
                 MOVE "subscription" TO RM-COST-LABEL
                 MOVE 12 TO RM-COST-LABELLEN
              END-IF
           END-IF.

       RS-ROUTE-READINESS.
           MOVE 0 TO RM-READY-STATE
           MOVE SPACES TO RM-READY-NOTE
           MOVE 0 TO RM-READY-NOTELEN
           IF RM-CLAUDE-PRESENT = 1
              MOVE 1 TO RM-READY-STATE
              MOVE "not_ported: Claude Code route readiness"
                TO RM-READY-NOTE
              PERFORM RS-TRIM-READY-NOTE
              EXIT PARAGRAPH
           END-IF
           IF RM-BILLINGLEN = 5 AND RM-BILLING(1:5) = "local"
              IF RM-CRED-PRESENT = 1
                 MOVE 1 TO RM-READY-STATE
                 MOVE "not_ported: credential file validation"
                   TO RM-READY-NOTE
                 MOVE " is not available" TO RS-LIT
                 PERFORM RS-APPEND-READY-NOTE
                 PERFORM RS-TRIM-READY-NOTE
              END-IF
              EXIT PARAGRAPH
           END-IF
           IF RM-BILLINGLEN = 7 AND RM-BILLING(1:7) = "metered"
              IF RM-CRED-PRESENT = 0
                 MOVE 2 TO RM-READY-STATE
                 MOVE "API key and balance not verified offline"
                   TO RM-READY-NOTE
                 PERFORM RS-TRIM-READY-NOTE
                 EXIT PARAGRAPH
              END-IF
              CALL "sp_file_exists" USING RM-CRED RM-CREDLEN
                RS-EXISTS RETURNING RS-RC
              IF RS-EXISTS NOT = 1
                 MOVE 1 TO RM-READY-STATE
                 MOVE 0 TO RM-READY-NOTELEN
                 MOVE SPACES TO RM-READY-NOTE
                 IF RM-CREDLEN >= 14 AND
                    RM-CRED(RM-CREDLEN - 13:14) = "/openrouter.key"
                    MOVE "save the key with: skein login openrouter"
                      TO RM-READY-NOTE
                    PERFORM RS-TRIM-READY-NOTE
                 ELSE
                    STRING "the key file is missing: "
                      RM-CRED(1:RM-CREDLEN)
                      DELIMITED BY SIZE INTO RM-READY-NOTE
                    END-STRING
                    MOVE 0 TO RM-READY-NOTELEN
                    PERFORM VARYING RS-J FROM 512 BY -1
                       UNTIL RS-J < 1
                       IF RM-READY-NOTE(RS-J:1) NOT = SPACE
                          MOVE RS-J TO RM-READY-NOTELEN
                          EXIT PERFORM
                       END-IF
                    END-PERFORM
                 END-IF
                 EXIT PARAGRAPH
              END-IF
              MOVE 1 TO RM-READY-STATE
              MOVE "not_ported: credential file validation"
                TO RM-READY-NOTE
              MOVE " is not available" TO RS-LIT
              PERFORM RS-APPEND-READY-NOTE
              PERFORM RS-TRIM-READY-NOTE
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO RM-READY-STATE
           MOVE "not_ported: subscription route readiness"
             TO RM-READY-NOTE
           PERFORM RS-TRIM-READY-NOTE.

       RS-VALIDATE-LIMITS.
           IF RS-LIMITS-PRESENT NOT = 1
              EXIT PARAGRAPH
           END-IF
           IF RS-LIM-REQ < 1 OR RS-LIM-REQ > 200
              MOVE 1 TO RS-FAIL
              MOVE RS-LIM-REQ TO RS-FMT-VAL
              PERFORM RS-FMT-NUM
              MOVE SPACES TO RS-ERR
              STRING 'route "' RS-ROUTE-NAME(1:RS-ROUTE-NAMELEN)
                '": limits.max_requests out of bounds (1..=200): '
                RS-FMT-S(1:RS-FMT-SLEN)
                DELIMITED BY SIZE INTO RS-ERR
              END-STRING
              EXIT PARAGRAPH
           END-IF
           IF RS-LIM-TOOL < 1 OR RS-LIM-TOOL > 500
              MOVE 1 TO RS-FAIL
              MOVE RS-LIM-TOOL TO RS-FMT-VAL
              PERFORM RS-FMT-NUM
              MOVE SPACES TO RS-ERR
              STRING 'route "' RS-ROUTE-NAME(1:RS-ROUTE-NAMELEN)
                '": limits.max_tool_calls out of bounds (1..=500): '
                RS-FMT-S(1:RS-FMT-SLEN)
                DELIMITED BY SIZE INTO RS-ERR
              END-STRING
              EXIT PARAGRAPH
           END-IF
           IF RS-LIM-WALL < 1 OR RS-LIM-WALL > 28800
              MOVE 1 TO RS-FAIL
              MOVE RS-LIM-WALL TO RS-FMT-VAL
              PERFORM RS-FMT-NUM
              MOVE SPACES TO RS-ERR
              STRING 'route "' RS-ROUTE-NAME(1:RS-ROUTE-NAMELEN)
                '": limits.max_wall_seconds out of bounds '
                '(1..=28800): ' RS-FMT-S(1:RS-FMT-SLEN)
                DELIMITED BY SIZE INTO RS-ERR
              END-STRING
              EXIT PARAGRAPH
           END-IF
           IF RS-LIM-SUBREQ < 0 OR RS-LIM-SUBREQ > 500
              MOVE 1 TO RS-FAIL
              MOVE RS-LIM-SUBREQ TO RS-FMT-VAL
              PERFORM RS-FMT-NUM
              MOVE SPACES TO RS-ERR
              STRING 'route "' RS-ROUTE-NAME(1:RS-ROUTE-NAMELEN)
                '": limits.max_subagent_requests out of bounds '
                '(0..=500): ' RS-FMT-S(1:RS-FMT-SLEN)
                DELIMITED BY SIZE INTO RS-ERR
              END-STRING
              EXIT PARAGRAPH
           END-IF
           IF RS-LIM-SEARCH < 0 OR RS-LIM-SEARCH > 500
              MOVE 1 TO RS-FAIL
              MOVE RS-LIM-SEARCH TO RS-FMT-VAL
              PERFORM RS-FMT-NUM
              MOVE SPACES TO RS-ERR
              STRING 'route "' RS-ROUTE-NAME(1:RS-ROUTE-NAMELEN)
                '": limits.max_searches out of bounds (0..=500): '
                RS-FMT-S(1:RS-FMT-SLEN)
                DELIMITED BY SIZE INTO RS-ERR
              END-STRING
              EXIT PARAGRAPH
           END-IF
           IF RS-LIM-CONC < 1 OR RS-LIM-CONC > 8
              MOVE 1 TO RS-FAIL
              MOVE RS-LIM-CONC TO RS-FMT-VAL
              PERFORM RS-FMT-NUM
              MOVE SPACES TO RS-ERR
              STRING 'route "' RS-ROUTE-NAME(1:RS-ROUTE-NAMELEN)
                '": limits.max_subagent_concurrency out of bounds '
                '(1..=8): ' RS-FMT-S(1:RS-FMT-SLEN)
                DELIMITED BY SIZE INTO RS-ERR
              END-STRING
           END-IF.

       RS-ASSEMBLE-OFFERS.
           MOVE 0 TO RS-OFFER-COUNT RS-EXCL-COUNT
           IF RS-VIEW-PRESENT NOT = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO RS-CAND-COUNT
           IF RS-SUB-PRESENT = 1
              PERFORM VARYING RS-OI FROM 1 BY 1
                 UNTIL RS-OI > RS-SUB-COUNT
                 ADD 1 TO RS-CAND-COUNT
                 MOVE RS-SB-LEN(RS-OI) TO RS-CAND-LEN(RS-CAND-COUNT)
                 IF RS-SB-LEN(RS-OI) > 0
                    MOVE RS-SB-TEXT(RS-OI)(1:RS-SB-LEN(RS-OI))
                      TO RS-CAND-TEXT(RS-CAND-COUNT)
                        (1:RS-SB-LEN(RS-OI))
                 END-IF
              END-PERFORM
           ELSE
              PERFORM VARYING RS-OI FROM 1 BY 1
                 UNTIL RS-OI > RS-ROUTE-COUNT
                 ADD 1 TO RS-CAND-COUNT
                 MOVE RS-RT-LEN(RS-OI) TO RS-CAND-LEN(RS-CAND-COUNT)
                 IF RS-RT-LEN(RS-OI) > 0
                    MOVE RS-RT-TEXT(RS-OI)(1:RS-RT-LEN(RS-OI))
                      TO RS-CAND-TEXT(RS-CAND-COUNT)
                        (1:RS-RT-LEN(RS-OI))
                 END-IF
              END-PERFORM
           END-IF
           PERFORM VARYING RS-OI FROM 1 BY 1
              UNTIL RS-OI > RS-CAND-COUNT OR RS-FAIL = 1
              MOVE RS-CAND-TEXT(RS-OI)(1:RS-CAND-LEN(RS-OI))
                TO RM-NAME(1:RS-CAND-LEN(RS-OI))
              MOVE RS-CAND-LEN(RS-OI) TO RM-NAMELEN
              MOVE 0 TO RM-USE-EFFORT
              PERFORM RS-LOAD-ROUTE-META
              IF RM-ERRKIND NOT = 0
                 CONTINUE
              ELSE
                 MOVE 0 TO RS-SKIP
                 IF RS-SUB-PRESENT = 0 AND RM-SPENDS-MONEY = 1
                    IF RM-NAMELEN NOT = RS-ROUTE-NAMELEN OR
                       RM-NAME(1:RM-NAMELEN) NOT =
                       RS-ROUTE-NAME(1:RS-ROUTE-NAMELEN)
                       MOVE 1 TO RS-SKIP
                    END-IF
                 END-IF
                 IF RS-SKIP = 0
                    IF RM-READY-STATE = 1
                       PERFORM RS-ADD-EXCLUDED
                    ELSE
                       IF RM-PRICE-PRESENT = 1
                          MOVE 1 TO RS-FAIL
                          MOVE SPACES TO RS-ERR
                          STRING 'not_ported: price formatting for '
                            'route "' RM-NAME(1:RM-NAMELEN)
                            '" is not available'
                            DELIMITED BY SIZE INTO RS-ERR
                          END-STRING
                       ELSE
                          PERFORM RS-BUILD-OFFER-WORDS
                          PERFORM RS-ADD-OFFER
                       END-IF
                    END-IF
                 END-IF
              END-IF
           END-PERFORM.

       RS-ADD-EXCLUDED.
           IF RS-EXCL-COUNT < 64
              ADD 1 TO RS-EXCL-COUNT
              MOVE RM-NAMELEN TO RS-EX-ROUTELEN(RS-EXCL-COUNT)
              IF RM-NAMELEN > 0
                 MOVE RM-NAME(1:RM-NAMELEN)
                   TO RS-EX-ROUTE(RS-EXCL-COUNT)(1:RM-NAMELEN)
              END-IF
              MOVE RM-READY-NOTELEN
                TO RS-EX-REASONLEN(RS-EXCL-COUNT)
              IF RM-READY-NOTELEN > 0
                 MOVE RM-READY-NOTE(1:RM-READY-NOTELEN)
                   TO RS-EX-REASON(RS-EXCL-COUNT)
                     (1:RM-READY-NOTELEN)
              END-IF
           END-IF.

       RS-BUILD-OFFER-WORDS.
           MOVE SPACES TO RM-WORDS
           MOVE 0 TO RM-WORDSLEN
           MOVE SPACES TO RS-LIT
           IF RM-MODELLEN > 0
              MOVE RM-MODEL(1:RM-MODELLEN)
                TO RS-LIT(1:RM-MODELLEN)
           END-IF
           MOVE RM-MODELLEN TO RS-LITLEN
           PERFORM RS-WORD-APPEND
           IF RM-GOODFOR-PRESENT = 1 AND RM-GOODFORLEN > 0
              MOVE SPACES TO RS-LIT
              MOVE RM-GOODFOR(1:RM-GOODFORLEN)
                TO RS-LIT(1:RM-GOODFORLEN)
              MOVE RM-GOODFORLEN TO RS-LITLEN
              PERFORM RS-WORD-APPEND
           END-IF
           MOVE SPACES TO RS-LIT
           IF RM-COST-LABELLEN > 0
              MOVE RM-COST-LABEL(1:RM-COST-LABELLEN)
                TO RS-LIT(1:RM-COST-LABELLEN)
           END-IF
           MOVE RM-COST-LABELLEN TO RS-LITLEN
           PERFORM RS-WORD-APPEND
           IF RM-EFFORTS-COUNT > 0
              MOVE SPACES TO RS-EFF-PART
              MOVE 1 TO RS-N
              STRING "effort " DELIMITED BY SIZE
                INTO RS-EFF-PART WITH POINTER RS-N
              END-STRING
              PERFORM VARYING RS-J FROM 1 BY 1
                 UNTIL RS-J > RM-EFFORTS-COUNT
                 IF RS-J > 1
                    MOVE "/" TO RS-EFF-PART(RS-N:1)
                    ADD 1 TO RS-N
                 END-IF
                 IF RM-EF-LEN(RS-J) > 0
                    IF RS-N + RM-EF-LEN(RS-J) - 1 > 8192
                       MOVE 1 TO RS-FAIL
                       MOVE SPACES TO RS-ERR
                       STRING "resource_limit: offer effort text"
                         " too large" DELIMITED BY SIZE INTO RS-ERR
                       END-STRING
                       EXIT PARAGRAPH
                    END-IF
                    MOVE RM-EF-TEXT(RS-J)(1:RM-EF-LEN(RS-J))
                      TO RS-EFF-PART(RS-N:RM-EF-LEN(RS-J))
                    ADD RM-EF-LEN(RS-J) TO RS-N
                 END-IF
              END-PERFORM
              COMPUTE RS-EFF-PARTLEN = RS-N - 1
              MOVE SPACES TO RS-LIT
              IF RS-EFF-PARTLEN > 0
                 MOVE RS-EFF-PART(1:RS-EFF-PARTLEN)
                   TO RS-LIT(1:RS-EFF-PARTLEN)
              END-IF
              MOVE RS-EFF-PARTLEN TO RS-LITLEN
              PERFORM RS-WORD-APPEND
           END-IF.

       RS-WORD-APPEND.
           IF RM-WORDSLEN > 0 AND RS-LITLEN > 0
              IF RM-WORDSLEN + 2 + RS-LITLEN > 4096
                 MOVE 1 TO RS-FAIL
                 MOVE "resource_limit: offer text too large" TO RS-ERR
                 EXIT PARAGRAPH
              END-IF
              MOVE "; " TO RM-WORDS(RM-WORDSLEN + 1:2)
              ADD 2 TO RM-WORDSLEN
           END-IF
           IF RS-LITLEN > 0
              IF RM-WORDSLEN + RS-LITLEN > 4096
                 MOVE 1 TO RS-FAIL
                 MOVE "resource_limit: offer text too large" TO RS-ERR
                 EXIT PARAGRAPH
              END-IF
              MOVE RS-LIT(1:RS-LITLEN)
                TO RM-WORDS(RM-WORDSLEN + 1:RS-LITLEN)
              ADD RS-LITLEN TO RM-WORDSLEN
           END-IF.

       RS-ADD-OFFER.
           IF RS-OFFER-COUNT < 64
              ADD 1 TO RS-OFFER-COUNT
              MOVE RM-NAMELEN TO RS-OF-ROUTELEN(RS-OFFER-COUNT)
              IF RM-NAMELEN > 0
                 MOVE RM-NAME(1:RM-NAMELEN)
                   TO RS-OF-ROUTE(RS-OFFER-COUNT)(1:RM-NAMELEN)
              END-IF
              MOVE RM-WORDSLEN TO RS-OF-WORDSLEN(RS-OFFER-COUNT)
              IF RM-WORDSLEN > 0
                 MOVE RM-WORDS(1:RM-WORDSLEN)
                   TO RS-OF-WORDS(RS-OFFER-COUNT)(1:RM-WORDSLEN)
              END-IF
           END-IF.

       RS-ASSEMBLE-SPECIALISTS.
           IF RS-VIEW-PRESENT NOT = 1 OR RS-AUTO NOT = 1 OR
              RS-OFFER-COUNT = 0
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING RS-SI FROM 1 BY 1
              UNTIL RS-SI > RS-DEL-COUNT OR RS-FAIL = 1
              MOVE 0 TO RS-OK
              PERFORM VARYING RS-SJ FROM 1 BY 1
                 UNTIL RS-SJ > RS-SPEC-COUNT OR RS-OK = 1
                 IF RS-SP-ROLELEN(RS-SJ) = RS-DL-LEN(RS-SI) AND
                    RS-SP-ROLE(RS-SJ)(1:RS-SP-ROLELEN(RS-SJ)) =
                    RS-DL-TEXT(RS-SI)(1:RS-DL-LEN(RS-SI))
                    MOVE 1 TO RS-OK
                 END-IF
              END-PERFORM
              IF RS-OK = 0
                 MOVE RS-DL-TEXT(RS-SI)(1:RS-DL-LEN(RS-SI))
                   TO EV-SP-NAME(1:RS-DL-LEN(RS-SI))
                 MOVE RS-DL-LEN(RS-SI) TO EV-SP-NAMELEN
                 PERFORM RS-EVALUATE-SPECIALIST
              END-IF
           END-PERFORM.

       RS-EVALUATE-SPECIALIST.
           MOVE 0 TO EV-ELIGIBLE-COUNT EV-PREF-ROUTE-PRESENT
           MOVE 0 TO EV-CAN-READ EV-CAN-WRITE EV-PURPOSE-PRESENT
           MOVE 0 TO EV-PURPOSELEN EV-ACCESSLEN EV-BRIEFSLEN
           MOVE 0 TO EV-SUMMARYLEN EV-PROJ-OPTIN
           MOVE SPACES TO EV-PURPOSE EV-ACCESS EV-BRIEFS
           MOVE SPACES TO EV-SUMMARY EV-SPEC-JSON EV-ERR
           MOVE 0 TO EV-SPEC-JSONLEN
           CALL "ROLE-OPEN" USING RS-CONFIG RS-CONFIGLEN
             EV-SP-NAME EV-SP-NAMELEN RS-HERE RS-HERELEN
             EV-SPEC-JSON 1048576 EV-SPEC-JSONLEN EV-ERR
           IF EV-ERR NOT = SPACES
              EXIT PARAGRAPH
           END-IF
           PERFORM RS-EXTRACT-SPEC
           IF RS-FAIL = 1
              MOVE 0 TO RS-FAIL
              EXIT PARAGRAPH
           END-IF
           IF SP-FROM-LEN = 7 AND SP-FROM(1:7) = "project"
              PERFORM RS-PROJECT-OPTIN
              IF EV-PROJ-OPTIN NOT = 1
                 EXIT PARAGRAPH
              END-IF
           END-IF
           IF SP-PREF-PRESENT = 1
              MOVE 0 TO RS-OK
              PERFORM VARYING RS-J FROM 1 BY 1
                 UNTIL RS-J > SP-ROUTE-COUNT OR RS-OK = 1
                 IF SP-RT-LEN(RS-J) = SP-PREF-LEN AND
                    SP-RT-TEXT(RS-J)(1:SP-PREF-LEN) =
                    SP-PREF(1:SP-PREF-LEN)
                    MOVE 1 TO RS-OK
                 END-IF
              END-PERFORM
              IF RS-OK = 0
                 EXIT PARAGRAPH
              END-IF
           END-IF
           PERFORM RS-BUILD-ELIGIBLE
           IF RS-FAIL = 1 OR EV-ELIGIBLE-COUNT = 0
              EXIT PARAGRAPH
           END-IF
      * Choose preferred route.
           MOVE 0 TO EV-PREF-ROUTE-PRESENT
           IF SP-PREF-PRESENT = 1
              PERFORM VARYING RS-J FROM 1 BY 1
                 UNTIL RS-J > EV-ELIGIBLE-COUNT OR
                 EV-PREF-ROUTE-PRESENT = 1
                 IF EV-EL-LEN(RS-J) = SP-PREF-LEN AND
                    EV-EL-TEXT(RS-J)(1:SP-PREF-LEN) =
                    SP-PREF(1:SP-PREF-LEN)
                    MOVE 1 TO EV-PREF-ROUTE-PRESENT
                    MOVE SP-PREF-LEN TO EV-PREF-ROUTELEN
                    MOVE SP-PREF(1:SP-PREF-LEN)
                      TO EV-PREF-ROUTE(1:SP-PREF-LEN)
                 END-IF
              END-PERFORM
           ELSE
              IF SP-ROUTE-COUNT > 0
                 PERFORM VARYING RS-J FROM 1 BY 1
                    UNTIL RS-J > EV-ELIGIBLE-COUNT OR
                    EV-PREF-ROUTE-PRESENT = 1
                    IF EV-EL-LEN(RS-J) = SP-RT-LEN(1) AND
                       EV-EL-TEXT(RS-J)(1:SP-RT-LEN(1)) =
                       SP-RT-TEXT(1)(1:SP-RT-LEN(1))
                       MOVE 1 TO EV-PREF-ROUTE-PRESENT
                       MOVE SP-RT-LEN(1) TO EV-PREF-ROUTELEN
                       MOVE SP-RT-TEXT(1)(1:SP-RT-LEN(1))
                         TO EV-PREF-ROUTE(1:SP-RT-LEN(1))
                    END-IF
                 END-PERFORM
              END-IF
           END-IF
           IF EV-PREF-ROUTE-PRESENT = 0
              MOVE 1 TO EV-PREF-ROUTE-PRESENT
              MOVE EV-EL-LEN(1) TO EV-PREF-ROUTELEN
              IF EV-EL-LEN(1) > 0
                 MOVE EV-EL-TEXT(1)(1:EV-EL-LEN(1))
                   TO EV-PREF-ROUTE(1:EV-EL-LEN(1))
              END-IF
           END-IF
      * View intersection.
           MOVE 0 TO EV-CAN-READ EV-CAN-WRITE
           IF RS-VIEW-PRESENT = 1 AND SP-VIEW-PRESENT = 1
              PERFORM RS-CANON-VIEWS
              PERFORM RS-VIEW-READ-INTERSECT
              IF EV-CAN-READ = 1
                 PERFORM RS-VIEW-WRITE-INTERSECT
              END-IF
           END-IF
           IF EV-CAN-READ = 0
              EXIT PARAGRAPH
           END-IF
      * Limits intersection.
           MOVE RS-LIM-REQ TO EV-MAX-REQ
           IF SP-LIM-REQ < EV-MAX-REQ
              MOVE SP-LIM-REQ TO EV-MAX-REQ
           END-IF
           MOVE RS-LIM-TOOL TO EV-MAX-TOOL
           IF SP-LIM-TOOL < EV-MAX-TOOL
              MOVE SP-LIM-TOOL TO EV-MAX-TOOL
           END-IF
           MOVE RS-LIM-WALL TO EV-MAX-WALL
           IF SP-LIM-WALL < EV-MAX-WALL
              MOVE SP-LIM-WALL TO EV-MAX-WALL
           END-IF
           MOVE RS-LIM-CONC TO EV-MAX-CONC
           IF SP-LIM-CONC < EV-MAX-CONC
              MOVE SP-LIM-CONC TO EV-MAX-CONC
           END-IF
           PERFORM RS-SPEC-PURPOSE
           IF RS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF EV-CAN-READ = 1 AND EV-CAN-WRITE = 1
              MOVE "read/write (single-writer)" TO EV-ACCESS
              MOVE 26 TO EV-ACCESSLEN
           ELSE
              MOVE "read-only" TO EV-ACCESS
              MOVE 9 TO EV-ACCESSLEN
           END-IF
           PERFORM RS-SPEC-BRIEFS
           IF RS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM RS-SPEC-SUMMARY
           IF RS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM RS-ADD-SPECIALIST.

       RS-BUILD-ELIGIBLE.
           MOVE 0 TO EV-ELIGIBLE-COUNT
      * Preferred/default route first if both sides allow it.
           MOVE 0 TO RS-OK
           IF SP-PREF-PRESENT = 1
              MOVE SPACES TO RS-TMP-STR
              IF SP-PREF-LEN > 0
                 MOVE SP-PREF(1:SP-PREF-LEN)
                   TO RS-TMP-STR(1:SP-PREF-LEN)
              END-IF
              MOVE SP-PREF-LEN TO RS-TMP-STRLEN
              PERFORM RS-ADD-ELIGIBLE-IF-ALLOWED
           ELSE
              IF SP-ROUTE-COUNT > 0
                 MOVE SPACES TO RS-TMP-STR
                 IF SP-RT-LEN(1) > 0
                    MOVE SP-RT-TEXT(1)(1:SP-RT-LEN(1))
                      TO RS-TMP-STR(1:SP-RT-LEN(1))
                 END-IF
                 MOVE SP-RT-LEN(1) TO RS-TMP-STRLEN
                 PERFORM RS-ADD-ELIGIBLE-IF-ALLOWED
              END-IF
           END-IF
           PERFORM VARYING RS-I FROM 1 BY 1
              UNTIL RS-I > SP-ROUTE-COUNT
              MOVE SPACES TO RS-TMP-STR
              IF SP-RT-LEN(RS-I) > 0
                 MOVE SP-RT-TEXT(RS-I)(1:SP-RT-LEN(RS-I))
                   TO RS-TMP-STR(1:SP-RT-LEN(RS-I))
              END-IF
              MOVE SP-RT-LEN(RS-I) TO RS-TMP-STRLEN
              PERFORM RS-ADD-ELIGIBLE-IF-ALLOWED
           END-PERFORM
      * Remove routes that are not readable or locally known unready.
           MOVE 1 TO RS-K
           PERFORM UNTIL RS-K > EV-ELIGIBLE-COUNT
              MOVE EV-EL-TEXT(RS-K)(1:EV-EL-LEN(RS-K))
                TO RM-NAME(1:EV-EL-LEN(RS-K))
              MOVE EV-EL-LEN(RS-K) TO RM-NAMELEN
              MOVE 0 TO RM-USE-EFFORT
              PERFORM RS-LOAD-ROUTE-META
              IF RM-ERRKIND NOT = 0 OR RM-READY-STATE = 1
                 PERFORM RS-REMOVE-ELIGIBLE
              ELSE
                 IF RM-PRICE-PRESENT = 1
                    MOVE 1 TO RS-FAIL
                    MOVE SPACES TO RS-ERR
                    STRING 'not_ported: price formatting for route "'
                      RM-NAME(1:RM-NAMELEN)
                      '" is not available'
                      DELIMITED BY SIZE INTO RS-ERR
                    END-STRING
                 ELSE
                    ADD 1 TO RS-K
                 END-IF
              END-IF
           END-PERFORM.

       RS-ADD-ELIGIBLE-IF-ALLOWED.
           IF RS-TMP-STRLEN < 1 OR RS-TMP-STRLEN > 256
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO RS-OK
           PERFORM VARYING RS-J FROM 1 BY 1
              UNTIL RS-J > RS-OFFER-COUNT OR RS-OK = 1
              IF RS-OF-ROUTELEN(RS-J) = RS-TMP-STRLEN AND
                 RS-OF-ROUTE(RS-J)(1:RS-OF-ROUTELEN(RS-J)) =
                 RS-TMP-STR(1:RS-TMP-STRLEN)
                 MOVE 1 TO RS-OK
              END-IF
           END-PERFORM
           IF RS-OK = 0
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO RS-OK
           PERFORM VARYING RS-J FROM 1 BY 1
              UNTIL RS-J > SP-ROUTE-COUNT OR RS-OK = 1
              IF SP-RT-LEN(RS-J) = RS-TMP-STRLEN AND
                 SP-RT-TEXT(RS-J)(1:SP-RT-LEN(RS-J)) =
                 RS-TMP-STR(1:RS-TMP-STRLEN)
                 MOVE 1 TO RS-OK
              END-IF
           END-PERFORM
           IF RS-OK = 0
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO RS-OK
           PERFORM VARYING RS-J FROM 1 BY 1
              UNTIL RS-J > EV-ELIGIBLE-COUNT OR RS-OK = 1
              IF EV-EL-LEN(RS-J) = RS-TMP-STRLEN AND
                 EV-EL-TEXT(RS-J)(1:EV-EL-LEN(RS-J)) =
                 RS-TMP-STR(1:RS-TMP-STRLEN)
                 MOVE 1 TO RS-OK
              END-IF
           END-PERFORM
           IF RS-OK = 0 AND EV-ELIGIBLE-COUNT < 64
              ADD 1 TO EV-ELIGIBLE-COUNT
              MOVE RS-TMP-STRLEN
                TO EV-EL-LEN(EV-ELIGIBLE-COUNT)
              MOVE RS-TMP-STR(1:RS-TMP-STRLEN)
                TO EV-EL-TEXT(EV-ELIGIBLE-COUNT)
                  (1:RS-TMP-STRLEN)
           END-IF.

       RS-REMOVE-ELIGIBLE.
           PERFORM VARYING RS-J FROM RS-K BY 1
              UNTIL RS-J >= EV-ELIGIBLE-COUNT
              MOVE EV-EL-LEN(RS-J + 1)
                TO EV-EL-LEN(RS-J)
              IF EV-EL-LEN(RS-J + 1) > 0
                 MOVE EV-EL-TEXT(RS-J + 1)
                   (1:EV-EL-LEN(RS-J + 1))
                   TO EV-EL-TEXT(RS-J)
                     (1:EV-EL-LEN(RS-J + 1))
              END-IF
           END-PERFORM
           SUBTRACT 1 FROM EV-ELIGIBLE-COUNT.

       RS-EXTRACT-SPEC.
           MOVE 0 TO RS-FAIL
           MOVE SPACES TO SP-FROM SP-ABOUT SP-PREF SP-EFFORT SP-SYS
           MOVE 0 TO SP-FROM-LEN SP-ABOUT-PRESENT SP-ABOUT-LEN
           MOVE 0 TO SP-ROUTE-COUNT SP-PREF-PRESENT SP-PREF-LEN
           MOVE 0 TO SP-EFFORT-PRESENT SP-EFFORT-LEN
           MOVE 0 TO SP-SYS-PRESENT SP-SYS-LEN SP-VIEW-PRESENT
           MOVE 0 TO SP-VIEW-READ-COUNT SP-VIEW-WRITE-COUNT
           MOVE 60 TO SP-VIEW-TIMEOUT
           MOVE 16384 TO SP-VIEW-MAXOUT
           MOVE 20 TO SP-LIM-REQ
           MOVE 40 TO SP-LIM-TOOL
           MOVE 600 TO SP-LIM-WALL
           MOVE 100 TO SP-LIM-SUBREQ
           MOVE 40 TO SP-LIM-SEARCH
           MOVE 8 TO SP-LIM-CONC
           MOVE SPACES TO RS-JERR
           CALL "JSON-PARSE" USING EV-SPEC-JSON EV-SPEC-JSONLEN
             RS-ROOT RS-JERR RS-JERRPOS
           IF RS-ROOT = 0
              MOVE 1 TO RS-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE "from" TO RS-KEY
           MOVE 4 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD > 0
              CALL "JSON-GET-STRING" USING RS-CHILD RS-STR
                1048576 RS-STRLEN RS-JERR
              IF RS-JERR = SPACES AND RS-STRLEN <= 16
                 MOVE RS-STRLEN TO SP-FROM-LEN
                 IF RS-STRLEN > 0
                    MOVE RS-STR(1:RS-STRLEN)
                      TO SP-FROM(1:RS-STRLEN)
                 END-IF
              END-IF
           END-IF
           MOVE "about" TO RS-KEY
           MOVE 5 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD > 0
              CALL "JSON-TYPE" USING RS-CHILD RS-TYPE
              IF RS-TYPE = 3
                 CALL "JSON-GET-STRING" USING RS-CHILD SP-ABOUT
                   65536 SP-ABOUT-LEN RS-JERR
                 IF RS-JERR = SPACES
                    MOVE 1 TO SP-ABOUT-PRESENT
                 END-IF
              END-IF
           END-IF
           MOVE "routes" TO RS-KEY
           MOVE 6 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD > 0
              CALL "JSON-ARRAY-COUNT" USING RS-CHILD RS-CNT
              IF RS-CNT > 64
                 MOVE 64 TO RS-CNT
              END-IF
              PERFORM VARYING RS-I FROM 1 BY 1 UNTIL RS-I > RS-CNT
                 CALL "JSON-ARRAY-AT" USING RS-CHILD RS-I RS-ITEM
                 CALL "JSON-GET-STRING" USING RS-ITEM RS-STR
                   1048576 RS-STRLEN RS-JERR
                 IF RS-JERR = SPACES AND RS-STRLEN <= 256
                    ADD 1 TO SP-ROUTE-COUNT
                    MOVE RS-STRLEN TO SP-RT-LEN(SP-ROUTE-COUNT)
                    IF RS-STRLEN > 0
                       MOVE RS-STR(1:RS-STRLEN)
                         TO SP-RT-TEXT(SP-ROUTE-COUNT)
                           (1:RS-STRLEN)
                    END-IF
                 END-IF
              END-PERFORM
           END-IF
           MOVE "preferred_model" TO RS-KEY
           MOVE 15 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD > 0
              CALL "JSON-TYPE" USING RS-CHILD RS-TYPE
              IF RS-TYPE = 3
                 CALL "JSON-GET-STRING" USING RS-CHILD RS-STR
                   1048576 RS-STRLEN RS-JERR
                 IF RS-JERR = SPACES AND RS-STRLEN <= 256
                    MOVE 1 TO SP-PREF-PRESENT
                    MOVE RS-STRLEN TO SP-PREF-LEN
                    IF RS-STRLEN > 0
                       MOVE RS-STR(1:RS-STRLEN)
                         TO SP-PREF(1:RS-STRLEN)
                    END-IF
                 END-IF
              END-IF
           END-IF
           MOVE "effort" TO RS-KEY
           MOVE 6 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD > 0
              CALL "JSON-TYPE" USING RS-CHILD RS-TYPE
              IF RS-TYPE = 3
                 CALL "JSON-GET-STRING" USING RS-CHILD RS-STR
                   1048576 RS-STRLEN RS-JERR
                 IF RS-JERR = SPACES AND RS-STRLEN <= 256
                    MOVE 1 TO SP-EFFORT-PRESENT
                    MOVE RS-STRLEN TO SP-EFFORT-LEN
                    IF RS-STRLEN > 0
                       MOVE RS-STR(1:RS-STRLEN)
                         TO SP-EFFORT(1:RS-STRLEN)
                    END-IF
                 END-IF
              END-IF
           END-IF
           MOVE "system_prompt" TO RS-KEY
           MOVE 13 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD > 0
              CALL "JSON-TYPE" USING RS-CHILD RS-TYPE
              IF RS-TYPE = 3
                 CALL "JSON-GET-STRING" USING RS-CHILD SP-SYS
                   131200 SP-SYS-LEN RS-JERR
                 IF RS-JERR = SPACES
                    MOVE 1 TO SP-SYS-PRESENT
                 END-IF
              END-IF
           END-IF
           MOVE "view" TO RS-KEY
           MOVE 4 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD > 0
              CALL "JSON-TYPE" USING RS-CHILD RS-TYPE
              IF RS-TYPE = 1
                 MOVE 1 TO SP-VIEW-PRESENT
                 MOVE RS-CHILD TO RS-CHILD2
                 MOVE "read" TO RS-KEY
                 MOVE 4 TO RS-KEYLEN
                 CALL "JSON-FIND" USING RS-CHILD2 RS-KEY RS-KEYLEN
                   RS-ITEM
                 IF RS-ITEM > 0
                    CALL "JSON-ARRAY-COUNT" USING RS-ITEM RS-CNT
                    IF RS-CNT > 32
                       MOVE 32 TO RS-CNT
                    END-IF
                    PERFORM VARYING RS-I FROM 1 BY 1
                       UNTIL RS-I > RS-CNT
                       CALL "JSON-ARRAY-AT" USING RS-ITEM RS-I
                         RS-CHILD
                       CALL "JSON-GET-STRING" USING RS-CHILD RS-STR
                         1048576 RS-STRLEN RS-JERR
                       IF RS-JERR = SPACES AND RS-STRLEN <= 4096
                          ADD 1 TO SP-VIEW-READ-COUNT
                          MOVE RS-STRLEN
                            TO SP-VR-LEN(SP-VIEW-READ-COUNT)
                          IF RS-STRLEN > 0
                             MOVE RS-STR(1:RS-STRLEN)
                               TO SP-VR-TEXT(SP-VIEW-READ-COUNT)
                                 (1:RS-STRLEN)
                          END-IF
                       END-IF
                    END-PERFORM
                 END-IF
                 MOVE "write" TO RS-KEY
                 MOVE 5 TO RS-KEYLEN
                 CALL "JSON-FIND" USING RS-CHILD2 RS-KEY RS-KEYLEN
                   RS-ITEM
                 IF RS-ITEM > 0
                    CALL "JSON-ARRAY-COUNT" USING RS-ITEM RS-CNT
                    IF RS-CNT > 32
                       MOVE 32 TO RS-CNT
                    END-IF
                    PERFORM VARYING RS-I FROM 1 BY 1
                       UNTIL RS-I > RS-CNT
                       CALL "JSON-ARRAY-AT" USING RS-ITEM RS-I
                         RS-CHILD
                       CALL "JSON-GET-STRING" USING RS-CHILD RS-STR
                         1048576 RS-STRLEN RS-JERR
                       IF RS-JERR = SPACES AND RS-STRLEN <= 4096
                          ADD 1 TO SP-VIEW-WRITE-COUNT
                          MOVE RS-STRLEN
                            TO SP-VW-LEN(SP-VIEW-WRITE-COUNT)
                          IF RS-STRLEN > 0
                             MOVE RS-STR(1:RS-STRLEN)
                               TO SP-VW-TEXT(SP-VIEW-WRITE-COUNT)
                                 (1:RS-STRLEN)
                          END-IF
                       END-IF
                    END-PERFORM
                 END-IF
                 MOVE "timeout_seconds" TO RS-KEY
                 MOVE 15 TO RS-KEYLEN
                 CALL "JSON-FIND" USING RS-CHILD2 RS-KEY RS-KEYLEN
                   RS-ITEM
                 IF RS-ITEM > 0
                    CALL "JSON-GET-INT" USING RS-ITEM RS-VAL RS-OK
                    IF RS-OK = 1
                       MOVE RS-VAL TO SP-VIEW-TIMEOUT
                    END-IF
                 END-IF
                 MOVE "max_output_bytes" TO RS-KEY
                 MOVE 16 TO RS-KEYLEN
                 CALL "JSON-FIND" USING RS-CHILD2 RS-KEY RS-KEYLEN
                   RS-ITEM
                 IF RS-ITEM > 0
                    CALL "JSON-GET-INT" USING RS-ITEM RS-VAL RS-OK
                    IF RS-OK = 1
                       MOVE RS-VAL TO SP-VIEW-MAXOUT
                    END-IF
                 END-IF
              END-IF
           END-IF
           MOVE "limits" TO RS-KEY
           MOVE 6 TO RS-KEYLEN
           PERFORM RS-FIND
           IF RS-CHILD > 0
              CALL "JSON-TYPE" USING RS-CHILD RS-TYPE
              IF RS-TYPE = 1
                 MOVE RS-CHILD TO RS-CHILD2
                 MOVE "max_requests" TO RS-KEY
                 MOVE 12 TO RS-KEYLEN
                 CALL "JSON-FIND" USING RS-CHILD2 RS-KEY RS-KEYLEN
                   RS-ITEM
                 IF RS-ITEM > 0
                    CALL "JSON-GET-INT" USING RS-ITEM RS-VAL RS-OK
                    IF RS-OK = 1
                       MOVE RS-VAL TO SP-LIM-REQ
                    END-IF
                 END-IF
                 MOVE "max_tool_calls" TO RS-KEY
                 MOVE 14 TO RS-KEYLEN
                 CALL "JSON-FIND" USING RS-CHILD2 RS-KEY RS-KEYLEN
                   RS-ITEM
                 IF RS-ITEM > 0
                    CALL "JSON-GET-INT" USING RS-ITEM RS-VAL RS-OK
                    IF RS-OK = 1
                       MOVE RS-VAL TO SP-LIM-TOOL
                    END-IF
                 END-IF
                 MOVE "max_wall_seconds" TO RS-KEY
                 MOVE 16 TO RS-KEYLEN
                 CALL "JSON-FIND" USING RS-CHILD2 RS-KEY RS-KEYLEN
                   RS-ITEM
                 IF RS-ITEM > 0
                    CALL "JSON-GET-INT" USING RS-ITEM RS-VAL RS-OK
                    IF RS-OK = 1
                       MOVE RS-VAL TO SP-LIM-WALL
                    END-IF
                 END-IF
                 MOVE "max_subagent_requests" TO RS-KEY
                 MOVE 21 TO RS-KEYLEN
                 CALL "JSON-FIND" USING RS-CHILD2 RS-KEY RS-KEYLEN
                   RS-ITEM
                 IF RS-ITEM > 0
                    CALL "JSON-GET-INT" USING RS-ITEM RS-VAL RS-OK
                    IF RS-OK = 1
                       MOVE RS-VAL TO SP-LIM-SUBREQ
                    END-IF
                 END-IF
                 MOVE "max_searches" TO RS-KEY
                 MOVE 12 TO RS-KEYLEN
                 CALL "JSON-FIND" USING RS-CHILD2 RS-KEY RS-KEYLEN
                   RS-ITEM
                 IF RS-ITEM > 0
                    CALL "JSON-GET-INT" USING RS-ITEM RS-VAL RS-OK
                    IF RS-OK = 1
                       MOVE RS-VAL TO SP-LIM-SEARCH
                    END-IF
                 END-IF
                 MOVE "max_subagent_concurrency" TO RS-KEY
                 MOVE 24 TO RS-KEYLEN
                 CALL "JSON-FIND" USING RS-CHILD2 RS-KEY RS-KEYLEN
                   RS-ITEM
                 IF RS-ITEM > 0
                    CALL "JSON-GET-INT" USING RS-ITEM RS-VAL RS-OK
                    IF RS-OK = 1
                       MOVE RS-VAL TO SP-LIM-CONC
                    END-IF
                 END-IF
              END-IF
           END-IF.

       RS-PROJECT-OPTIN.
           MOVE 0 TO EV-PROJ-OPTIN
           MOVE 0 TO EV-PROJ-FOUND
           IF RS-ALLOW-COUNT = 0
              EXIT PARAGRAPH
           END-IF
           CALL "sp_realpath" USING RS-HERE RS-HERELEN
             CV-HERE-REAL RS-REALMAX CV-HERE-REALLEN
             RETURNING RS-RC
           IF RS-RC NOT = 0
              EXIT PARAGRAPH
           END-IF
      * Find the repository root boundary by walking upward for .git.
           MOVE CV-HERE-REAL(1:CV-HERE-REALLEN)
             TO RS-CUR-PATH(1:CV-HERE-REALLEN)
           MOVE CV-HERE-REALLEN TO RS-CUR-LEN
           MOVE CV-HERE-REAL(1:CV-HERE-REALLEN)
             TO RS-TOP-PATH(1:CV-HERE-REALLEN)
           MOVE CV-HERE-REALLEN TO RS-TOP-LEN
           PERFORM UNTIL RS-CUR-LEN = 0
              MOVE RS-CUR-PATH(1:RS-CUR-LEN)
                TO RS-PROBE-PATH(1:RS-CUR-LEN)
              MOVE RS-CUR-LEN TO RS-PROBE-LEN
              IF RS-CUR-LEN + 5 <= 4096
                 MOVE "/.git" TO RS-PROBE-PATH(RS-CUR-LEN + 1:5)
                 ADD 5 TO RS-PROBE-LEN
                 CALL "sp_file_exists" USING RS-PROBE-PATH
                   RS-PROBE-LEN RS-EXISTS RETURNING RS-RC
                 IF RS-EXISTS = 1
                    MOVE RS-CUR-PATH(1:RS-CUR-LEN)
                      TO RS-TOP-PATH(1:RS-CUR-LEN)
                    MOVE RS-CUR-LEN TO RS-TOP-LEN
                    EXIT PERFORM
                 END-IF
              END-IF
              MOVE RS-CUR-PATH(1:RS-CUR-LEN) TO RS-PATH(1:RS-CUR-LEN)
              MOVE RS-CUR-LEN TO RS-PATHLEN
              PERFORM RS-CALC-PARENT
              MOVE RS-PARENT-PATH(1:RS-PARENT-LEN)
                TO RS-CUR-PATH(1:RS-PARENT-LEN)
              MOVE RS-PARENT-LEN TO RS-CUR-LEN
              IF RS-CUR-LEN <= 1
                 MOVE RS-CUR-PATH(1:RS-CUR-LEN)
                   TO RS-PROBE-PATH(1:RS-CUR-LEN)
                 MOVE RS-CUR-LEN TO RS-PROBE-LEN
                 IF RS-CUR-LEN + 5 <= 4096
                    MOVE "/.git" TO RS-PROBE-PATH(RS-CUR-LEN + 1:5)
                    ADD 5 TO RS-PROBE-LEN
                    CALL "sp_file_exists" USING RS-PROBE-PATH
                      RS-PROBE-LEN RS-EXISTS RETURNING RS-RC
                    IF RS-EXISTS = 1
                       MOVE RS-CUR-PATH(1:RS-CUR-LEN)
                         TO RS-TOP-PATH(1:RS-CUR-LEN)
                       MOVE RS-CUR-LEN TO RS-TOP-LEN
                    END-IF
                 END-IF
                 EXIT PERFORM
              END-IF
           END-PERFORM
      * Find the nearest .skein/roles between here and top inclusive.
           MOVE CV-HERE-REAL(1:CV-HERE-REALLEN)
             TO RS-CUR-PATH(1:CV-HERE-REALLEN)
           MOVE CV-HERE-REALLEN TO RS-CUR-LEN
           MOVE 0 TO RS-OK
           PERFORM UNTIL RS-CUR-LEN = 0 OR RS-OK = 1
              IF RS-CUR-LEN + 13 <= 4096
                 MOVE RS-CUR-PATH(1:RS-CUR-LEN)
                   TO RS-PROBE-PATH(1:RS-CUR-LEN)
                 MOVE RS-CUR-LEN TO RS-PROBE-LEN
                 MOVE "/.skein/roles"
                   TO RS-PROBE-PATH(RS-CUR-LEN + 1:13)
                 ADD 13 TO RS-PROBE-LEN
                 CALL "sp_is_dir" USING RS-PROBE-PATH RS-PROBE-LEN
                   RS-ISDIR RETURNING RS-RC
                 IF RS-ISDIR = 1
                    MOVE RS-CUR-PATH(1:RS-CUR-LEN)
                      TO EV-PROJ-ROOT(1:RS-CUR-LEN)
                    MOVE RS-CUR-LEN TO EV-PROJ-ROOTLEN
                    MOVE 1 TO EV-PROJ-FOUND
                    MOVE 1 TO RS-OK
                    EXIT PERFORM
                 END-IF
              END-IF
              IF RS-CUR-LEN = RS-TOP-LEN
                 IF RS-CUR-PATH(1:RS-CUR-LEN) =
                    RS-TOP-PATH(1:RS-TOP-LEN)
                    EXIT PERFORM
                 END-IF
              END-IF
              MOVE RS-CUR-PATH(1:RS-CUR-LEN) TO RS-PATH(1:RS-CUR-LEN)
              MOVE RS-CUR-LEN TO RS-PATHLEN
              PERFORM RS-CALC-PARENT
              MOVE RS-PARENT-PATH(1:RS-PARENT-LEN)
                TO RS-CUR-PATH(1:RS-PARENT-LEN)
              MOVE RS-PARENT-LEN TO RS-CUR-LEN
           END-PERFORM
           IF EV-PROJ-FOUND NOT = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING RS-I FROM 1 BY 1
              UNTIL RS-I > RS-ALLOW-COUNT OR EV-PROJ-OPTIN = 1
              MOVE SPACES TO RS-STR
              MOVE RS-AL-TEXT(RS-I)(1:RS-AL-LEN(RS-I))
                TO RS-STR(1:RS-AL-LEN(RS-I))
              MOVE RS-AL-LEN(RS-I) TO RS-STRLEN
              MOVE 0 TO EV-COLON
              PERFORM VARYING RS-J FROM RS-STRLEN BY -1
                 UNTIL RS-J < 1 OR EV-COLON > 0
                 IF RS-STR(RS-J:1) = ":"
                    MOVE RS-J TO EV-COLON
                 END-IF
              END-PERFORM
              IF EV-COLON > 1 AND EV-COLON < RS-STRLEN
                 COMPUTE EV-OPTIN-DIRLEN = EV-COLON - 1
                 COMPUTE EV-OPTIN-NAMELEN = RS-STRLEN - EV-COLON
                 MOVE SPACES TO EV-OPTIN-NAME
                 MOVE RS-STR(EV-COLON + 1:EV-OPTIN-NAMELEN)
                   TO EV-OPTIN-NAME(1:EV-OPTIN-NAMELEN)
                 IF EV-OPTIN-NAMELEN = EV-SP-NAMELEN
                    IF EV-OPTIN-NAME(1:EV-OPTIN-NAMELEN) =
                       EV-SP-NAME(1:EV-SP-NAMELEN)
                       MOVE RS-STR(1:EV-OPTIN-DIRLEN)
                         TO RS-PATH(1:EV-OPTIN-DIRLEN)
                       MOVE EV-OPTIN-DIRLEN TO RS-PATHLEN
                       CALL "sp_realpath" USING RS-PATH RS-PATHLEN
                         RS-REAL RS-REALMAX RS-REALLEN RETURNING RS-RC
                       IF RS-RC = 0 AND
                          RS-REALLEN = EV-PROJ-ROOTLEN
                          IF RS-REAL(1:RS-REALLEN) =
                             EV-PROJ-ROOT(1:EV-PROJ-ROOTLEN)
                             MOVE 1 TO EV-PROJ-OPTIN
                          END-IF
                       END-IF
                    END-IF
                 END-IF
              END-IF
           END-PERFORM.

       RS-CALC-PARENT.
           MOVE SPACES TO RS-PARENT-PATH
           MOVE 0 TO RS-PARENT-LEN
           IF RS-PATHLEN <= 1
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO RS-N
           PERFORM VARYING RS-J FROM RS-PATHLEN BY -1
              UNTIL RS-J < 1
              IF RS-PATH(RS-J:1) = "/"
                 MOVE RS-J TO RS-N
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF RS-N = 0
              EXIT PARAGRAPH
           END-IF
           IF RS-N = 1
              MOVE "/" TO RS-PARENT-PATH(1:1)
              MOVE 1 TO RS-PARENT-LEN
           ELSE
              COMPUTE RS-PARENT-LEN = RS-N - 1
              MOVE RS-PATH(1:RS-PARENT-LEN)
                TO RS-PARENT-PATH(1:RS-PARENT-LEN)
           END-IF.

       RS-CANON-VIEWS.
           MOVE 0 TO CV-LEAD-READ-COUNT CV-LEAD-WRITE-COUNT
           MOVE 0 TO CV-SPEC-READ-COUNT CV-SPEC-WRITE-COUNT
           MOVE 0 TO CV-HERE-DONE
           PERFORM VARYING RS-I FROM 1 BY 1
              UNTIL RS-I > RS-VIEW-READ-COUNT
              MOVE RS-VR-TEXT(RS-I)(1:RS-VR-LEN(RS-I))
                TO CV-A(1:RS-VR-LEN(RS-I))
              MOVE RS-VR-LEN(RS-I) TO CV-ALEN
              PERFORM RS-CANON-ONE
              IF CV-COVERED = 1
                 ADD 1 TO CV-LEAD-READ-COUNT
                 MOVE CV-BLEN TO CV-LR-LEN(CV-LEAD-READ-COUNT)
                 IF CV-BLEN > 0
                    MOVE CV-B(1:CV-BLEN)
                      TO CV-LR-TEXT(CV-LEAD-READ-COUNT)
                        (1:CV-BLEN)
                 END-IF
              END-IF
           END-PERFORM
           PERFORM VARYING RS-I FROM 1 BY 1
              UNTIL RS-I > RS-VIEW-WRITE-COUNT
              MOVE RS-VW-TEXT(RS-I)(1:RS-VW-LEN(RS-I))
                TO CV-A(1:RS-VW-LEN(RS-I))
              MOVE RS-VW-LEN(RS-I) TO CV-ALEN
              PERFORM RS-CANON-ONE
              IF CV-COVERED = 1
                 ADD 1 TO CV-LEAD-WRITE-COUNT
                 MOVE CV-BLEN TO CV-LW-LEN(CV-LEAD-WRITE-COUNT)
                 IF CV-BLEN > 0
                    MOVE CV-B(1:CV-BLEN)
                      TO CV-LW-TEXT(CV-LEAD-WRITE-COUNT)
                        (1:CV-BLEN)
                 END-IF
              END-IF
           END-PERFORM
           PERFORM VARYING RS-I FROM 1 BY 1
              UNTIL RS-I > SP-VIEW-READ-COUNT
              MOVE SP-VR-TEXT(RS-I)(1:SP-VR-LEN(RS-I))
                TO CV-A(1:SP-VR-LEN(RS-I))
              MOVE SP-VR-LEN(RS-I) TO CV-ALEN
              PERFORM RS-CANON-ONE
              IF CV-COVERED = 1
                 ADD 1 TO CV-SPEC-READ-COUNT
                 MOVE CV-BLEN TO CV-SR-LEN(CV-SPEC-READ-COUNT)
                 IF CV-BLEN > 0
                    MOVE CV-B(1:CV-BLEN)
                      TO CV-SR-TEXT(CV-SPEC-READ-COUNT)
                        (1:CV-BLEN)
                 END-IF
              END-IF
           END-PERFORM
           PERFORM VARYING RS-I FROM 1 BY 1
              UNTIL RS-I > SP-VIEW-WRITE-COUNT
              MOVE SP-VW-TEXT(RS-I)(1:SP-VW-LEN(RS-I))
                TO CV-A(1:SP-VW-LEN(RS-I))
              MOVE SP-VW-LEN(RS-I) TO CV-ALEN
              PERFORM RS-CANON-ONE
              IF CV-COVERED = 1
                 ADD 1 TO CV-SPEC-WRITE-COUNT
                 MOVE CV-BLEN TO CV-SW-LEN(CV-SPEC-WRITE-COUNT)
                 IF CV-BLEN > 0
                    MOVE CV-B(1:CV-BLEN)
                      TO CV-SW-TEXT(CV-SPEC-WRITE-COUNT)
                        (1:CV-BLEN)
                 END-IF
              END-IF
           END-PERFORM.

       RS-CANON-ONE.
           MOVE 0 TO CV-COVERED
           MOVE SPACES TO CV-B
           MOVE 0 TO CV-BLEN
           IF CV-ALEN = 1 AND CV-A(1:1) = "."
              IF CV-HERE-DONE = 0
                 CALL "sp_realpath" USING RS-HERE RS-HERELEN
                   CV-HERE-REAL RS-REALMAX CV-HERE-REALLEN
                   RETURNING RS-RC
                 IF RS-RC = 0
                    MOVE 1 TO CV-HERE-DONE
                 END-IF
              END-IF
              IF CV-HERE-DONE = 1
                 MOVE CV-HERE-REAL(1:CV-HERE-REALLEN)
                   TO CV-B(1:CV-HERE-REALLEN)
                 MOVE CV-HERE-REALLEN TO CV-BLEN
                 MOVE 1 TO CV-COVERED
              END-IF
              EXIT PARAGRAPH
           END-IF
           IF CV-ALEN < 1 OR CV-A(1:1) NOT = "/"
              EXIT PARAGRAPH
           END-IF
           CALL "sp_realpath" USING CV-A CV-ALEN
             RS-REAL RS-REALMAX RS-REALLEN RETURNING RS-RC
           IF RS-RC = 0 AND RS-REALLEN <= 4096
              MOVE RS-REAL(1:RS-REALLEN) TO CV-B(1:RS-REALLEN)
              MOVE RS-REALLEN TO CV-BLEN
              MOVE 1 TO CV-COVERED
           END-IF.

       RS-VIEW-READ-INTERSECT.
           MOVE 0 TO CV-FOUND
           PERFORM VARYING RS-I FROM 1 BY 1
              UNTIL RS-I > CV-LEAD-READ-COUNT OR CV-FOUND = 1
              MOVE CV-LR-TEXT(RS-I)(1:CV-LR-LEN(RS-I))
                TO RS-PATH-CMP-A(1:CV-LR-LEN(RS-I))
              MOVE CV-LR-LEN(RS-I) TO RS-PATH-CMP-ALEN
              PERFORM VARYING RS-J FROM 1 BY 1
                 UNTIL RS-J > CV-SPEC-READ-COUNT OR CV-FOUND = 1
                 MOVE CV-SR-TEXT(RS-J)(1:CV-SR-LEN(RS-J))
                   TO RS-PATH-CMP-B(1:CV-SR-LEN(RS-J))
                 MOVE CV-SR-LEN(RS-J) TO RS-PATH-CMP-BLEN
                 PERFORM RS-PATH-COVERS
                 IF RS-PATH-CMP-COVERED = 1
                    MOVE 1 TO CV-FOUND
                 END-IF
                 PERFORM RS-PATH-COVERS-REV
                 IF RS-PATH-CMP-COVERED = 1
                    MOVE 1 TO CV-FOUND
                 END-IF
              END-PERFORM
           END-PERFORM
           IF CV-FOUND = 1
              MOVE 1 TO EV-CAN-READ
           END-IF.

       RS-VIEW-WRITE-INTERSECT.
           MOVE 0 TO CV-FOUND
           PERFORM VARYING RS-I FROM 1 BY 1
              UNTIL RS-I > CV-LEAD-WRITE-COUNT OR CV-FOUND = 1
              MOVE CV-LW-TEXT(RS-I)(1:CV-LW-LEN(RS-I))
                TO RS-PATH-CMP-A(1:CV-LW-LEN(RS-I))
              MOVE CV-LW-LEN(RS-I) TO RS-PATH-CMP-ALEN
              PERFORM VARYING RS-J FROM 1 BY 1
                 UNTIL RS-J > CV-SPEC-WRITE-COUNT OR CV-FOUND = 1
                 MOVE CV-SW-TEXT(RS-J)(1:CV-SW-LEN(RS-J))
                   TO RS-PATH-CMP-B(1:CV-SW-LEN(RS-J))
                 MOVE CV-SW-LEN(RS-J) TO RS-PATH-CMP-BLEN
                 PERFORM RS-PATH-COVERS
                 IF RS-PATH-CMP-COVERED = 1
                    MOVE 1 TO CV-FOUND
                 END-IF
                 PERFORM RS-PATH-COVERS-REV
                 IF RS-PATH-CMP-COVERED = 1
                    MOVE 1 TO CV-FOUND
                 END-IF
              END-PERFORM
           END-PERFORM
           IF CV-FOUND = 1
              MOVE 1 TO EV-CAN-WRITE
           END-IF.

       RS-PATH-COVERS.
           MOVE 0 TO RS-PATH-CMP-COVERED
           IF RS-PATH-CMP-ALEN < 1 OR RS-PATH-CMP-BLEN < 1
              EXIT PARAGRAPH
           END-IF
           IF RS-PATH-CMP-ALEN = RS-PATH-CMP-BLEN
              IF RS-PATH-CMP-A(1:RS-PATH-CMP-ALEN) =
                 RS-PATH-CMP-B(1:RS-PATH-CMP-BLEN)
                 MOVE 1 TO RS-PATH-CMP-COVERED
              END-IF
              EXIT PARAGRAPH
           END-IF
           IF RS-PATH-CMP-ALEN = 1 AND RS-PATH-CMP-A(1:1) = "/"
              IF RS-PATH-CMP-B(1:1) = "/"
                 MOVE 1 TO RS-PATH-CMP-COVERED
              END-IF
              EXIT PARAGRAPH
           END-IF
           IF RS-PATH-CMP-BLEN > RS-PATH-CMP-ALEN
              IF RS-PATH-CMP-B(1:RS-PATH-CMP-ALEN) =
                 RS-PATH-CMP-A(1:RS-PATH-CMP-ALEN)
                 IF RS-PATH-CMP-B(RS-PATH-CMP-ALEN + 1:1) = "/"
                    MOVE 1 TO RS-PATH-CMP-COVERED
                 END-IF
              END-IF
           END-IF.

       RS-PATH-COVERS-REV.
           MOVE 0 TO RS-PATH-CMP-COVERED
           IF RS-PATH-CMP-ALEN < 1 OR RS-PATH-CMP-BLEN < 1
              EXIT PARAGRAPH
           END-IF
           IF RS-PATH-CMP-ALEN = RS-PATH-CMP-BLEN
              IF RS-PATH-CMP-A(1:RS-PATH-CMP-ALEN) =
                 RS-PATH-CMP-B(1:RS-PATH-CMP-BLEN)
                 MOVE 1 TO RS-PATH-CMP-COVERED
              END-IF
              EXIT PARAGRAPH
           END-IF
           IF RS-PATH-CMP-BLEN = 1 AND RS-PATH-CMP-B(1:1) = "/"
              IF RS-PATH-CMP-A(1:1) = "/"
                 MOVE 1 TO RS-PATH-CMP-COVERED
              END-IF
              EXIT PARAGRAPH
           END-IF
           IF RS-PATH-CMP-ALEN > RS-PATH-CMP-BLEN
              IF RS-PATH-CMP-A(1:RS-PATH-CMP-BLEN) =
                 RS-PATH-CMP-B(1:RS-PATH-CMP-BLEN)
                 IF RS-PATH-CMP-A(RS-PATH-CMP-BLEN + 1:1) = "/"
                    MOVE 1 TO RS-PATH-CMP-COVERED
                 END-IF
              END-IF
           END-IF.

       RS-SPEC-PURPOSE.
           MOVE 0 TO EV-PURPOSE-PRESENT
           MOVE SPACES TO EV-PURPOSE
           MOVE 0 TO EV-PURPOSELEN
           IF SP-ABOUT-PRESENT = 1 AND SP-ABOUT-LEN > 0
              IF SP-ABOUT-LEN > 4096
                 MOVE 1 TO RS-FAIL
                 MOVE "resource_limit: specialist purpose too large"
                   TO RS-ERR
                 EXIT PARAGRAPH
              END-IF
              MOVE 1 TO EV-PURPOSE-PRESENT
              MOVE SP-ABOUT-LEN TO EV-PURPOSELEN
              MOVE SP-ABOUT(1:SP-ABOUT-LEN)
                TO EV-PURPOSE(1:SP-ABOUT-LEN)
           ELSE
              IF SP-SYS-PRESENT = 1 AND SP-SYS-LEN > 0
                 PERFORM RS-PURPOSE-FROM-SYS
              END-IF
           END-IF
           IF EV-PURPOSE-PRESENT = 1 AND EV-PURPOSELEN > 0
              IF SP-FROM-LEN = 7 AND SP-FROM(1:7) = "project"
                 PERFORM RS-QUOTE-PURPOSE
              END-IF
           END-IF.

       RS-PURPOSE-FROM-SYS.
           MOVE 0 TO RS-I RS-J
           PERFORM VARYING RS-I FROM 1 BY 1
              UNTIL RS-I > SP-SYS-LEN
              IF SP-SYS(RS-I:1) = "." OR SP-SYS(RS-I:1) = X"0A"
                 MOVE RS-I TO RS-J
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF RS-J = 0
              MOVE SP-SYS-LEN TO RS-J
           END-IF
           IF RS-J > 4096
              MOVE 1 TO RS-FAIL
              MOVE "resource_limit: specialist purpose too large"
                TO RS-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO RS-TMP-STR
           IF RS-J > 0
              MOVE SP-SYS(1:RS-J) TO RS-TMP-STR(1:RS-J)
           END-IF
           MOVE RS-J TO RS-TMP-STRLEN
           PERFORM RS-TRIM-TMP
           IF RS-TMP-STRLEN > 0
              MOVE 1 TO EV-PURPOSE-PRESENT
              MOVE RS-TMP-STRLEN TO EV-PURPOSELEN
              MOVE RS-TMP-STR(1:RS-TMP-STRLEN)
                TO EV-PURPOSE(1:RS-TMP-STRLEN)
           END-IF.

       RS-TRIM-TMP.
           PERFORM VARYING RS-I FROM 4096 BY -1
              UNTIL RS-I < 1
              IF RS-TMP-STR(RS-I:1) NOT = SPACE
                 MOVE RS-I TO RS-TMP-STRLEN
                 EXIT PERFORM
              END-IF
           END-PERFORM
           MOVE 0 TO RS-I
           PERFORM VARYING RS-J FROM 1 BY 1
              UNTIL RS-J > RS-TMP-STRLEN
              IF RS-TMP-STR(RS-J:1) NOT = SPACE
                 MOVE RS-J TO RS-I
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF RS-I = 0
              MOVE 0 TO RS-TMP-STRLEN
              MOVE SPACES TO RS-TMP-STR
           ELSE
              IF RS-I > 1
                 COMPUTE RS-N = RS-TMP-STRLEN - RS-I + 1
                 MOVE SPACES TO RS-PART
                 MOVE RS-TMP-STR(RS-I:RS-N) TO RS-PART(1:RS-N)
                 MOVE SPACES TO RS-TMP-STR
                 MOVE RS-PART(1:RS-N) TO RS-TMP-STR(1:RS-N)
                 MOVE RS-N TO RS-TMP-STRLEN
              END-IF
           END-IF.

       RS-QUOTE-PURPOSE.
           MOVE SPACES TO RS-QUOTE-OUT
           MOVE 1 TO RS-N
           MOVE X"E2809C" TO RS-QUOTE-OUT(RS-N:3)
           ADD 3 TO RS-N
           PERFORM VARYING RS-I FROM 1 BY 1
              UNTIL RS-I > EV-PURPOSELEN
              IF RS-I + 2 <= EV-PURPOSELEN
                 IF EV-PURPOSE(RS-I:3) = X"E2809C" OR
                    EV-PURPOSE(RS-I:3) = X"E2809D"
                    MOVE "'" TO RS-QUOTE-OUT(RS-N:1)
                    ADD 1 TO RS-N
                    ADD 2 TO RS-I
                 ELSE
                    MOVE EV-PURPOSE(RS-I:1)
                      TO RS-QUOTE-OUT(RS-N:1)
                    ADD 1 TO RS-N
                 END-IF
              ELSE
                 MOVE EV-PURPOSE(RS-I:1)
                   TO RS-QUOTE-OUT(RS-N:1)
                 ADD 1 TO RS-N
              END-IF
           END-PERFORM
           MOVE X"E2809D" TO RS-QUOTE-OUT(RS-N:3)
           ADD 3 TO RS-N
           COMPUTE RS-QUOTE-OUTLEN = RS-N - 1
           IF RS-QUOTE-OUTLEN > 4096
              MOVE 1 TO RS-FAIL
              MOVE "resource_limit: specialist purpose too large"
                TO RS-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO EV-PURPOSE
           MOVE RS-QUOTE-OUT(1:RS-QUOTE-OUTLEN)
             TO EV-PURPOSE(1:RS-QUOTE-OUTLEN)
           MOVE RS-QUOTE-OUTLEN TO EV-PURPOSELEN.

       RS-SPEC-BRIEFS.
           MOVE SPACES TO EV-BRIEFS
           MOVE 0 TO EV-BRIEFSLEN
           PERFORM VARYING RS-BI FROM 1 BY 1
              UNTIL RS-BI > EV-ELIGIBLE-COUNT OR RS-FAIL = 1
              MOVE EV-EL-TEXT(RS-BI)(1:EV-EL-LEN(RS-BI))
                TO RM-NAME(1:EV-EL-LEN(RS-BI))
              MOVE EV-EL-LEN(RS-BI) TO RM-NAMELEN
              MOVE 0 TO RM-USE-EFFORT
              PERFORM RS-LOAD-ROUTE-META
              IF RM-ERRKIND = 0
                 IF RM-PRICE-PRESENT = 1
                    MOVE 1 TO RS-FAIL
                    MOVE SPACES TO RS-ERR
                    STRING 'not_ported: price formatting for route "'
                      RM-NAME(1:RM-NAMELEN)
                      '" is not available'
                      DELIMITED BY SIZE INTO RS-ERR
                    END-STRING
                 ELSE
                    MOVE SPACES TO EV-ROUTE-BRIEF
                    MOVE 1 TO RS-N
                    STRING RM-NAME(1:RM-NAMELEN)
                      DELIMITED BY SIZE
                      INTO EV-ROUTE-BRIEF WITH POINTER RS-N
                    END-STRING
                    IF EV-PREF-ROUTE-PRESENT = 1 AND
                       EV-ELIGIBLE-COUNT > 1
                       IF RM-NAMELEN = EV-PREF-ROUTELEN AND
                          RM-NAME(1:RM-NAMELEN) =
                          EV-PREF-ROUTE(1:EV-PREF-ROUTELEN)
                          MOVE "*" TO EV-ROUTE-BRIEF(RS-N:1)
                          ADD 1 TO RS-N
                       END-IF
                    END-IF
                    STRING " (" RM-MODEL(1:RM-MODELLEN)
                      ", " RM-COST-LABEL(1:RM-COST-LABELLEN)
                      ")" DELIMITED BY SIZE
                      INTO EV-ROUTE-BRIEF WITH POINTER RS-N
                    END-STRING
                    COMPUTE EV-ROUTE-BRIEFLEN = RS-N - 1
                    PERFORM RS-BRIEF-APPEND
                 END-IF
              END-IF
           END-PERFORM.

       RS-BRIEF-APPEND.
           IF EV-ROUTE-BRIEFLEN < 0 OR EV-ROUTE-BRIEFLEN > 1024
              MOVE 1 TO RS-FAIL
              MOVE "resource_limit: specialist summary too large"
                TO RS-ERR
              EXIT PARAGRAPH
           END-IF
           IF EV-BRIEFSLEN > 0
              IF EV-BRIEFSLEN + 2 + EV-ROUTE-BRIEFLEN > 8192
                 MOVE 1 TO RS-FAIL
                 MOVE "resource_limit: specialist summary too large"
                   TO RS-ERR
                 EXIT PARAGRAPH
              END-IF
              MOVE ", " TO EV-BRIEFS(EV-BRIEFSLEN + 1:2)
              ADD 2 TO EV-BRIEFSLEN
           END-IF
           IF EV-BRIEFSLEN + EV-ROUTE-BRIEFLEN > 8192
              MOVE 1 TO RS-FAIL
              MOVE "resource_limit: specialist summary too large"
                TO RS-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE EV-ROUTE-BRIEF(1:EV-ROUTE-BRIEFLEN)
             TO EV-BRIEFS(EV-BRIEFSLEN + 1:EV-ROUTE-BRIEFLEN)
           ADD EV-ROUTE-BRIEFLEN TO EV-BRIEFSLEN.

       RS-SPEC-SUMMARY.
           MOVE SPACES TO EV-SUMMARY
           MOVE 0 TO EV-SUMMARYLEN
           IF EV-PURPOSE-PRESENT = 1 AND EV-PURPOSELEN > 0
              MOVE EV-PURPOSE(1:EV-PURPOSELEN)
                TO EV-SUMMARY(1:EV-PURPOSELEN)
              MOVE EV-PURPOSELEN TO EV-SUMMARYLEN
           END-IF
           MOVE SPACES TO RS-LIT
           STRING "authority: " EV-ACCESS(1:EV-ACCESSLEN)
             DELIMITED BY SIZE INTO RS-LIT
           END-STRING
           PERFORM RS-SUMMARY-APPEND-LIT
           IF EV-BRIEFSLEN + 8 > 8192
              MOVE 1 TO RS-FAIL
              MOVE "resource_limit: specialist summary too large"
                TO RS-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO RS-LIT
           STRING "routes: " EV-BRIEFS(1:EV-BRIEFSLEN)
             DELIMITED BY SIZE INTO RS-LIT
           END-STRING
           PERFORM RS-SUMMARY-APPEND-LIT
           IF SP-EFFORT-PRESENT = 1
              MOVE SPACES TO RS-LIT
              STRING "effort: " SP-EFFORT(1:SP-EFFORT-LEN)
                DELIMITED BY SIZE INTO RS-LIT
              END-STRING
              PERFORM RS-SUMMARY-APPEND-LIT
           END-IF
           MOVE EV-MAX-REQ TO RS-FMT-VAL
           PERFORM RS-FMT-NUM
           MOVE SPACES TO RS-LIM-PART
           MOVE 1 TO RS-N
           STRING "limits: <= " RS-FMT-S(1:RS-FMT-SLEN)
             " req, <= " DELIMITED BY SIZE
             INTO RS-LIM-PART WITH POINTER RS-N
           END-STRING
           MOVE EV-MAX-TOOL TO RS-FMT-VAL
           PERFORM RS-FMT-NUM
           STRING RS-FMT-S(1:RS-FMT-SLEN)
             " cmd, <= " DELIMITED BY SIZE
             INTO RS-LIM-PART WITH POINTER RS-N
           END-STRING
           MOVE EV-MAX-WALL TO RS-FMT-VAL
           PERFORM RS-FMT-NUM
           STRING RS-FMT-S(1:RS-FMT-SLEN)
             "s, concurrency " DELIMITED BY SIZE
             INTO RS-LIM-PART WITH POINTER RS-N
           END-STRING
           MOVE EV-MAX-CONC TO RS-FMT-VAL
           PERFORM RS-FMT-NUM
           STRING RS-FMT-S(1:RS-FMT-SLEN)
             DELIMITED BY SIZE
             INTO RS-LIM-PART WITH POINTER RS-N
           END-STRING
           COMPUTE RS-LIM-PARTLEN = RS-N - 1
           MOVE SPACES TO RS-LIT
           MOVE RS-LIM-PART(1:RS-LIM-PARTLEN)
             TO RS-LIT(1:RS-LIM-PARTLEN)
           PERFORM RS-SUMMARY-APPEND-LIT.

       RS-SUMMARY-APPEND-LIT.
           MOVE 0 TO RS-LITLEN
           PERFORM VARYING RS-AJ FROM 8192 BY -1 UNTIL RS-AJ < 1
              IF RS-LIT(RS-AJ:1) NOT = SPACE
                 MOVE RS-AJ TO RS-LITLEN
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF RS-LITLEN = 0
              EXIT PARAGRAPH
           END-IF
           IF EV-SUMMARYLEN > 0
              IF EV-SUMMARYLEN + 2 + RS-LITLEN > 8192
                 MOVE 1 TO RS-FAIL
                 MOVE "resource_limit: specialist summary too large"
                   TO RS-ERR
                 EXIT PARAGRAPH
              END-IF
              MOVE "; " TO EV-SUMMARY(EV-SUMMARYLEN + 1:2)
              ADD 2 TO EV-SUMMARYLEN
           END-IF
           IF EV-SUMMARYLEN + RS-LITLEN > 8192
              MOVE 1 TO RS-FAIL
              MOVE "resource_limit: specialist summary too large"
                TO RS-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE RS-LIT(1:RS-LITLEN)
             TO EV-SUMMARY(EV-SUMMARYLEN + 1:RS-LITLEN)
           ADD RS-LITLEN TO EV-SUMMARYLEN.

       RS-ADD-SPECIALIST.
           IF RS-SPEC-COUNT < 64
              ADD 1 TO RS-SPEC-COUNT
              MOVE EV-SP-NAMELEN TO RS-SP-ROLELEN(RS-SPEC-COUNT)
              IF EV-SP-NAMELEN > 0
                 MOVE EV-SP-NAME(1:EV-SP-NAMELEN)
                   TO RS-SP-ROLE(RS-SPEC-COUNT)(1:EV-SP-NAMELEN)
              END-IF
              MOVE EV-SUMMARYLEN
                TO RS-SP-SUMMARYLEN(RS-SPEC-COUNT)
              IF EV-SUMMARYLEN > 0
                 MOVE EV-SUMMARY(1:EV-SUMMARYLEN)
                   TO RS-SP-SUMMARY(RS-SPEC-COUNT)
                     (1:EV-SUMMARYLEN)
              END-IF
              MOVE EV-ELIGIBLE-COUNT
                TO RS-SP-ROUTES-COUNT(RS-SPEC-COUNT)
              PERFORM VARYING RS-J FROM 1 BY 1
                 UNTIL RS-J > EV-ELIGIBLE-COUNT
                 MOVE EV-EL-LEN(RS-J)
                   TO RS-SP-RT-LEN(RS-SPEC-COUNT, RS-J)
                 IF EV-EL-LEN(RS-J) > 0
                    MOVE EV-EL-TEXT(RS-J)(1:EV-EL-LEN(RS-J))
                      TO RS-SP-RT-TEXT(RS-SPEC-COUNT, RS-J)
                        (1:EV-EL-LEN(RS-J))
                 END-IF
              END-PERFORM
              MOVE EV-PREF-ROUTE-PRESENT
                TO RS-SP-PREF-PRESENT(RS-SPEC-COUNT)
              MOVE EV-PREF-ROUTELEN
                TO RS-SP-PREF-LEN(RS-SPEC-COUNT)
              IF EV-PREF-ROUTELEN > 0
                 MOVE EV-PREF-ROUTE(1:EV-PREF-ROUTELEN)
                   TO RS-SP-PREF(RS-SPEC-COUNT)
                     (1:EV-PREF-ROUTELEN)
              END-IF
              MOVE SP-EFFORT-PRESENT
                TO RS-SP-EFF-PRESENT(RS-SPEC-COUNT)
              MOVE SP-EFFORT-LEN TO RS-SP-EFF-LEN(RS-SPEC-COUNT)
              IF SP-EFFORT-LEN > 0
                 MOVE SP-EFFORT(1:SP-EFFORT-LEN)
                   TO RS-SP-EFF(RS-SPEC-COUNT)(1:SP-EFFORT-LEN)
              END-IF
              MOVE EV-CAN-READ TO RS-SP-CAN-READ(RS-SPEC-COUNT)
              MOVE EV-CAN-WRITE TO RS-SP-CAN-WRITE(RS-SPEC-COUNT)
              MOVE 0 TO RS-SP-WEB(RS-SPEC-COUNT)
              MOVE 0 TO RS-SP-SEARCH(RS-SPEC-COUNT)
              MOVE EV-MAX-REQ TO RS-SP-REQ(RS-SPEC-COUNT)
              MOVE EV-MAX-TOOL TO RS-SP-TOOL(RS-SPEC-COUNT)
              MOVE EV-MAX-WALL TO RS-SP-WALL(RS-SPEC-COUNT)
              MOVE EV-MAX-CONC TO RS-SP-CONC(RS-SPEC-COUNT)
           END-IF.

       RS-FINISH-CONFIG.
           IF RS-STOP-PRESENT = 1
              MOVE SPACES TO RS-ERR
              CALL "CONFIG-STOP-VALIDATE" USING RS-STOP-WARN
                RS-STOP-WARNLEN RS-STOP-USD RS-STOP-USDLEN RS-ERR
              IF RS-ERR NOT = SPACES
                 MOVE 1 TO RS-FAIL
                 MOVE SPACES TO RS-LIT
                 STRING 'role "' RS-NAME(1:RS-NAMELEN) '": '
                   RS-ERR DELIMITED BY SIZE INTO RS-LIT
                 END-STRING
                 MOVE RS-LIT TO RS-ERR
                 EXIT PARAGRAPH
              END-IF
           END-IF
           IF RS-CHOSEN-SPENDS = 0
              MOVE 0 TO RS-STOP-PRESENT
           END-IF
           IF RS-VIEW-PRESENT = 1
              PERFORM RS-VALIDATE-VIEW
              IF RS-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
              PERFORM RS-SCAN-KEYS
              IF RS-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
           END-IF
           IF RS-DELEG-PRESENT = 1
              MOVE RS-DELEG-LEN TO RS-DELEGATIONLEN
              IF RS-DELEG-LEN > 0
                 MOVE RS-DELEG(1:RS-DELEG-LEN)
                   TO RS-DELEGATION(1:RS-DELEG-LEN)
              END-IF
           ELSE
              IF (RS-NAMELEN = 8 AND RS-NAME(1:8) = "research")
                 OR (RS-NAMELEN = 6 AND RS-NAME(1:6) = "review")
                 OR (RS-NAMELEN = 5 AND RS-NAME(1:5) = "audit")
                 MOVE "balanced" TO RS-DELEGATION
                 MOVE 8 TO RS-DELEGATIONLEN
              ELSE
                 MOVE "selective" TO RS-DELEGATION
                 MOVE 9 TO RS-DELEGATIONLEN
              END-IF
           END-IF.

       RS-VALIDATE-VIEW.
           IF RS-VIEW-READ-COUNT < 1
              MOVE 1 TO RS-FAIL
              MOVE SPACES TO RS-ERR
              STRING 'route "' RS-ROUTE-NAME(1:RS-ROUTE-NAMELEN)
                '": view.read must contain at least one absolute path'
                DELIMITED BY SIZE INTO RS-ERR
              END-STRING
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING RS-I FROM 1 BY 1
              UNTIL RS-I > RS-VIEW-READ-COUNT OR RS-FAIL = 1
              IF RS-VR-LEN(RS-I) = 1 AND RS-VR-TEXT(RS-I)(1:1) = "."
                 CONTINUE
              ELSE
                 IF RS-VR-LEN(RS-I) < 1 OR
                    RS-VR-TEXT(RS-I)(1:1) NOT = "/"
                    MOVE 1 TO RS-FAIL
                    MOVE SPACES TO RS-ERR
                    STRING 'route "'
                      RS-ROUTE-NAME(1:RS-ROUTE-NAMELEN)
                      '": view.read must contain at least one '
                      'absolute path'
                      DELIMITED BY SIZE INTO RS-ERR
                    END-STRING
                 END-IF
              END-IF
           END-PERFORM
           IF RS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING RS-I FROM 1 BY 1
              UNTIL RS-I > RS-VIEW-WRITE-COUNT OR RS-FAIL = 1
              MOVE RS-VW-TEXT(RS-I)(1:RS-VW-LEN(RS-I))
                TO RS-TMP-STR(1:RS-VW-LEN(RS-I))
              MOVE RS-VW-LEN(RS-I) TO RS-TMP-STRLEN
              IF RS-TMP-STRLEN = 1 AND RS-TMP-STR(1:1) = "."
                 MOVE RS-HERE(1:RS-HERELEN)
                   TO RS-TMP-STR(1:RS-HERELEN)
                 MOVE RS-HERELEN TO RS-TMP-STRLEN
              END-IF
              IF RS-TMP-STRLEN < 1 OR RS-TMP-STR(1:1) NOT = "/"
                 MOVE 1 TO RS-FAIL
                 MOVE SPACES TO RS-ERR
                 STRING 'route "'
                   RS-ROUTE-NAME(1:RS-ROUTE-NAMELEN)
                   '": view.write contains "'
                   RS-VW-TEXT(RS-I)(1:RS-VW-LEN(RS-I))
                   '", which is not inside a directory listed in '
                   'view.read'
                   DELIMITED BY SIZE INTO RS-ERR
                 END-STRING
                 EXIT PARAGRAPH
              END-IF
              MOVE 0 TO RS-OK
              PERFORM VARYING RS-J FROM 1 BY 1
                 UNTIL RS-J > RS-VIEW-READ-COUNT OR RS-OK = 1
                 MOVE RS-VR-TEXT(RS-J)(1:RS-VR-LEN(RS-J))
                   TO RS-PATH-CMP-A(1:RS-VR-LEN(RS-J))
                 MOVE RS-VR-LEN(RS-J) TO RS-PATH-CMP-ALEN
                 IF RS-PATH-CMP-ALEN = 1 AND
                    RS-PATH-CMP-A(1:1) = "."
                    MOVE RS-HERE(1:RS-HERELEN)
                      TO RS-PATH-CMP-A(1:RS-HERELEN)
                    MOVE RS-HERELEN TO RS-PATH-CMP-ALEN
                 END-IF
                 MOVE RS-TMP-STR(1:RS-TMP-STRLEN)
                   TO RS-PATH-CMP-B(1:RS-TMP-STRLEN)
                 MOVE RS-TMP-STRLEN TO RS-PATH-CMP-BLEN
                 PERFORM RS-PATH-COVERS
                 IF RS-PATH-CMP-COVERED = 1
                    MOVE 1 TO RS-OK
                 END-IF
              END-PERFORM
              IF RS-OK = 0
                 MOVE 1 TO RS-FAIL
                 MOVE SPACES TO RS-ERR
                 STRING 'route "'
                   RS-ROUTE-NAME(1:RS-ROUTE-NAMELEN)
                   '": view.write contains "'
                   RS-VW-TEXT(RS-I)(1:RS-VW-LEN(RS-I))
                   '", which is not inside a directory listed in '
                   'view.read'
                   DELIMITED BY SIZE INTO RS-ERR
                 END-STRING
              END-IF
           END-PERFORM
           IF RS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF RS-VIEW-TIMEOUT < 1 OR RS-VIEW-TIMEOUT > 600
              MOVE 1 TO RS-FAIL
              MOVE SPACES TO RS-ERR
              MOVE RS-VIEW-TIMEOUT TO RS-FMT-VAL
              PERFORM RS-FMT-NUM
              STRING 'route "' RS-ROUTE-NAME(1:RS-ROUTE-NAMELEN)
                '": view.timeout_seconds out of bounds (1..=600): '
                RS-FMT-S(1:RS-FMT-SLEN)
                DELIMITED BY SIZE INTO RS-ERR
              END-STRING
              EXIT PARAGRAPH
           END-IF
           IF RS-VIEW-MAXOUT < 256 OR RS-VIEW-MAXOUT > 262144
              MOVE 1 TO RS-FAIL
              MOVE SPACES TO RS-ERR
              MOVE RS-VIEW-MAXOUT TO RS-FMT-VAL
              PERFORM RS-FMT-NUM
              STRING 'route "' RS-ROUTE-NAME(1:RS-ROUTE-NAMELEN)
                '": view.max_output_bytes out of bounds '
                '(256..=262144): ' RS-FMT-S(1:RS-FMT-SLEN)
                DELIMITED BY SIZE INTO RS-ERR
              END-STRING
           END-IF.

       RS-SCAN-KEYS.
           MOVE 0 TO RS-KEY-COUNT
           IF RS-CONFIGLEN + 8 > 4096
              MOVE 1 TO RS-FAIL
              MOVE "resource_limit: config path too long" TO RS-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE RS-CONFIG(1:RS-CONFIGLEN)
             TO KS-DIR(1:RS-CONFIGLEN)
           MOVE "/routes" TO KS-DIR(RS-CONFIGLEN + 1:7)
           COMPUTE KS-DIRLEN = RS-CONFIGLEN + 7
           PERFORM RS-SCAN-KEY-DIR
           IF RS-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF RS-CONFIGLEN + 8 > 4096
              MOVE 1 TO RS-FAIL
              MOVE "resource_limit: config path too long" TO RS-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE RS-CONFIG(1:RS-CONFIGLEN)
             TO KS-DIR(1:RS-CONFIGLEN)
           MOVE "/search" TO KS-DIR(RS-CONFIGLEN + 1:7)
           COMPUTE KS-DIRLEN = RS-CONFIGLEN + 7
           CALL "sp_file_exists" USING KS-DIR KS-DIRLEN RS-EXISTS
             RETURNING KS-RC
           IF KS-RC NOT = 0
              MOVE 1 TO RS-FAIL
              MOVE SPACES TO RS-ERR
              STRING 'can''t determine which files contain keys: '
                KS-DIR(1:KS-DIRLEN) DELIMITED BY SIZE INTO RS-ERR
              END-STRING
           ELSE
              IF RS-EXISTS = 1
                 PERFORM RS-SCAN-KEY-DIR
              END-IF
           END-IF.

       RS-SCAN-KEY-DIR.
           MOVE SPACES TO KS-BUF
           MOVE 0 TO KS-BUFLEN
           CALL "sp_list_dir" USING KS-DIR KS-DIRLEN KS-BUF
             KS-BUFMAX KS-BUFLEN KS-COUNT RETURNING KS-RC
           IF KS-RC NOT = 0
              MOVE 1 TO RS-FAIL
              MOVE SPACES TO RS-ERR
              STRING 'can''t determine which files contain keys: '
                KS-DIR(1:KS-DIRLEN) DELIMITED BY SIZE INTO RS-ERR
              END-STRING
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO KS-OFF
           PERFORM UNTIL KS-OFF > KS-BUFLEN OR RS-FAIL = 1
              MOVE KS-BUF(KS-OFF:1) TO KS-TYPE
              ADD 1 TO KS-OFF
              MOVE 0 TO KS-NAMELEN
              PERFORM UNTIL KS-OFF > KS-BUFLEN OR
                 KS-BUF(KS-OFF:1) = X"00"
                 IF KS-NAMELEN < 1024
                    ADD 1 TO KS-NAMELEN
                    MOVE KS-BUF(KS-OFF:1) TO KS-NAME(KS-NAMELEN:1)
                 END-IF
                 ADD 1 TO KS-OFF
              END-PERFORM
              IF KS-OFF <= KS-BUFLEN
                 ADD 1 TO KS-OFF
              END-IF
              MOVE 0 TO KS-HAS-EXT KS-DOTPOS
              PERFORM VARYING KS-I FROM KS-NAMELEN BY -1
                 UNTIL KS-I < 1 OR KS-DOTPOS > 0
                 IF KS-NAME(KS-I:1) = "."
                    MOVE KS-I TO KS-DOTPOS
                 END-IF
              END-PERFORM
              IF KS-DOTPOS > 1
                 COMPUTE KS-EXTLEN = KS-NAMELEN - KS-DOTPOS
                 IF KS-EXTLEN = 4
                    MOVE KS-NAME(KS-DOTPOS + 1:4) TO KS-EXT(1:4)
                    PERFORM VARYING KS-J FROM 1 BY 1 UNTIL KS-J > 4
                       MOVE KS-EXT(KS-J:1) TO KS-CH
                       MOVE FUNCTION ORD(KS-CH) TO KS-ORD
                       IF KS-ORD >= 66 AND KS-ORD <= 91
                          COMPUTE KS-ORD = KS-ORD + 32
                          MOVE FUNCTION CHAR(KS-ORD) TO KS-CH
                          MOVE KS-CH TO KS-EXT(KS-J:1)
                       END-IF
                    END-PERFORM
                    IF KS-EXT(1:4) = "json"
                       MOVE 1 TO KS-HAS-EXT
                    END-IF
                 END-IF
              END-IF
              IF KS-HAS-EXT = 1
                 IF KS-DIRLEN + 1 + KS-NAMELEN > 4096
                    MOVE 1 TO RS-FAIL
                    MOVE "resource_limit: route path too long"
                      TO RS-ERR
                    EXIT PERFORM
                 END-IF
                 MOVE KS-DIR(1:KS-DIRLEN)
                   TO KS-FILE(1:KS-DIRLEN)
                 MOVE "/" TO KS-FILE(KS-DIRLEN + 1:1)
                 MOVE KS-NAME(1:KS-NAMELEN)
                   TO KS-FILE(KS-DIRLEN + 2:KS-NAMELEN)
                 COMPUTE KS-FILELEN = KS-DIRLEN + 1 + KS-NAMELEN
                 CALL "sp_read_file" USING KS-FILE KS-FILELEN
                   KS-RAW 4194304 KS-RAWLEN RETURNING KS-RC
                 IF KS-RC NOT = 0
                    MOVE 1 TO RS-FAIL
                    MOVE SPACES TO RS-ERR
                    STRING 'can''t determine which files contain keys: '
                      KS-FILE(1:KS-FILELEN)
                      DELIMITED BY SIZE INTO RS-ERR
                    END-STRING
                    EXIT PERFORM
                 END-IF
                 MOVE SPACES TO KS-ERR
                 CALL "JSON-PARSE" USING KS-RAW KS-RAWLEN KS-ROOT
                   KS-ERR KS-ERRPOS
                 IF KS-ROOT = 0
                    MOVE 1 TO RS-FAIL
                    MOVE SPACES TO RS-ERR
                    STRING 'can''t determine which files contain keys: '
                      KS-FILE(1:KS-FILELEN)
                      DELIMITED BY SIZE INTO RS-ERR
                    END-STRING
                    EXIT PERFORM
                 END-IF
                 MOVE "credential_file" TO KS-KEY
                 MOVE 15 TO KS-KEYLEN
                 CALL "JSON-FIND" USING KS-ROOT KS-KEY KS-KEYLEN
                   KS-CHILD
                 IF KS-CHILD > 0
                    CALL "JSON-TYPE" USING KS-CHILD KS-TYPE2
                    IF KS-TYPE2 = 3
                       CALL "JSON-GET-STRING" USING KS-CHILD KS-STR
                         4096 KS-STRLEN KS-ERR
                       IF KS-ERR = SPACES AND KS-STRLEN <= 4096
                          IF RS-KEY-COUNT < RS-MAX-KEYS
                             ADD 1 TO RS-KEY-COUNT
                             MOVE KS-STRLEN
                               TO RS-KY-LEN(RS-KEY-COUNT)
                             IF KS-STRLEN > 0
                                MOVE KS-STR(1:KS-STRLEN)
                                  TO RS-KY-TEXT(RS-KEY-COUNT)
                                    (1:KS-STRLEN)
                             END-IF
                          ELSE
                             MOVE 1 TO RS-FAIL
                             MOVE "resource_limit: too many view keys"
                               TO RS-ERR
                             EXIT PERFORM
                          END-IF
                       ELSE
                          MOVE 1 TO RS-FAIL
                          MOVE SPACES TO RS-ERR
                          STRING 'can''t determine which files contain '
                            'keys: ' KS-FILE(1:KS-FILELEN)
                            DELIMITED BY SIZE INTO RS-ERR
                          END-STRING
                          EXIT PERFORM
                       END-IF
                    END-IF
                 END-IF
              END-IF
           END-PERFORM.

       RS-IS-LOOPBACK.
           MOVE 0 TO KS-LOOPBACK
           MOVE SPACES TO KS-AUTH
           MOVE 0 TO KS-AUTHLEN
           IF RM-BASELEN > 7 AND
              RM-BASE(1:7) = "http://"
              MOVE RM-BASE(8:RM-BASELEN - 7)
                TO KS-AUTH(1:RM-BASELEN - 7)
              COMPUTE KS-AUTHLEN = RM-BASELEN - 7
           ELSE
              IF RM-BASELEN > 8 AND
                 RM-BASE(1:8) = "https://"
                 MOVE RM-BASE(9:RM-BASELEN - 8)
                   TO KS-AUTH(1:RM-BASELEN - 8)
                 COMPUTE KS-AUTHLEN = RM-BASELEN - 8
              ELSE
                 EXIT PARAGRAPH
              END-IF
           END-IF
           MOVE 0 TO KS-N
           PERFORM VARYING KS-I FROM 1 BY 1 UNTIL KS-I > KS-AUTHLEN
              IF KS-AUTH(KS-I:1) = "/" OR
                 KS-AUTH(KS-I:1) = "?" OR
                 KS-AUTH(KS-I:1) = "#"
                 MOVE KS-I TO KS-N
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF KS-N > 0
              COMPUTE KS-AUTHLEN = KS-N - 1
           END-IF
           IF KS-AUTHLEN < 1
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING KS-I FROM 1 BY 1
              UNTIL KS-I > KS-AUTHLEN
              IF KS-AUTH(KS-I:1) = "@"
                 EXIT PARAGRAPH
              END-IF
           END-PERFORM
           IF KS-AUTH(1:1) = "["
              MOVE 0 TO KS-N
              PERFORM VARYING KS-I FROM 2 BY 1
                 UNTIL KS-I > KS-AUTHLEN
                 IF KS-AUTH(KS-I:1) = "]"
                    MOVE KS-I TO KS-N
                    EXIT PERFORM
                 END-IF
              END-PERFORM
              IF KS-N = 0
                 EXIT PARAGRAPH
              END-IF
              IF KS-N = 5 AND KS-AUTH(2:3) = "::1"
                 IF KS-N = KS-AUTHLEN
                    MOVE 1 TO KS-LOOPBACK
                 ELSE
                    IF KS-AUTH(KS-N + 1:1) = ":"
                       IF KS-N + 1 >= KS-AUTHLEN
                          EXIT PARAGRAPH
                       END-IF
                       MOVE 0 TO KS-OK
                       COMPUTE KS-J = KS-N + 2
                       PERFORM VARYING KS-I FROM KS-J BY 1
                          UNTIL KS-I > KS-AUTHLEN
                          MOVE KS-AUTH(KS-I:1) TO KS-CH
                          MOVE FUNCTION ORD(KS-CH) TO KS-ORD
                          IF KS-ORD < 49 OR KS-ORD > 58
                             MOVE 1 TO KS-OK
                          END-IF
                       END-PERFORM
                       IF KS-OK = 0
                          MOVE 1 TO KS-LOOPBACK
                       END-IF
                    END-IF
                 END-IF
              END-IF
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO KS-N
           PERFORM VARYING KS-I FROM 1 BY 1 UNTIL KS-I > KS-AUTHLEN
              IF KS-AUTH(KS-I:1) = ":"
                 IF KS-N > 0
                    EXIT PARAGRAPH
                 END-IF
                 MOVE KS-I TO KS-N
              END-IF
           END-PERFORM
           MOVE SPACES TO KS-HOST
           MOVE 0 TO KS-HOSTLEN
           IF KS-N > 0
              COMPUTE KS-HOSTLEN = KS-N - 1
              IF KS-HOSTLEN > 0
                 MOVE KS-AUTH(1:KS-HOSTLEN) TO KS-HOST(1:KS-HOSTLEN)
              END-IF
              COMPUTE KS-PORTLEN = KS-AUTHLEN - KS-N
              IF KS-PORTLEN <= 0
                 EXIT PARAGRAPH
              END-IF
              MOVE SPACES TO KS-PORT
              IF KS-PORTLEN > 0
                 MOVE KS-AUTH(KS-N + 1:KS-PORTLEN)
                   TO KS-PORT(1:KS-PORTLEN)
              END-IF
           ELSE
              MOVE KS-AUTH(1:KS-AUTHLEN) TO KS-HOST(1:KS-AUTHLEN)
              MOVE KS-AUTHLEN TO KS-HOSTLEN
              MOVE 0 TO KS-PORTLEN
           END-IF
           IF KS-PORTLEN > 0
              PERFORM VARYING KS-I FROM 1 BY 1
                 UNTIL KS-I > KS-PORTLEN
                 MOVE KS-PORT(KS-I:1) TO KS-CH
                 MOVE FUNCTION ORD(KS-CH) TO KS-ORD
                 IF KS-ORD < 49 OR KS-ORD > 58
                    EXIT PARAGRAPH
                 END-IF
              END-PERFORM
           END-IF
           PERFORM VARYING KS-I FROM 1 BY 1 UNTIL KS-I > KS-HOSTLEN
              MOVE KS-HOST(KS-I:1) TO KS-CH
              MOVE FUNCTION ORD(KS-CH) TO KS-ORD
              IF KS-ORD >= 66 AND KS-ORD <= 91
                 COMPUTE KS-ORD = KS-ORD + 32
                 MOVE FUNCTION CHAR(KS-ORD) TO KS-CH
                 MOVE KS-CH TO KS-HOST(KS-I:1)
              END-IF
           END-PERFORM
           IF KS-HOSTLEN = 9 AND KS-HOST(1:9) = "127.0.0.1"
              MOVE 1 TO KS-LOOPBACK
           ELSE
              IF KS-HOSTLEN = 9 AND KS-HOST(1:9) = "localhost"
                 MOVE 1 TO KS-LOOPBACK
              END-IF
           END-IF.

       RS-FMT-NUM.
           MOVE RS-FMT-VAL TO RS-FMT-D
           MOVE RS-FMT-D TO RS-FMT-X
           MOVE SPACES TO RS-FMT-S
           MOVE 0 TO RS-FMT-SLEN
           MOVE 0 TO RS-FN
           PERFORM VARYING RS-FJ FROM 1 BY 1 UNTIL RS-FJ > 18
              IF RS-FN = 0
                 IF RS-FMT-X(RS-FJ:1) NOT = SPACE
                    ADD 1 TO RS-FN
                    MOVE RS-FMT-X(RS-FJ:1)
                      TO RS-FMT-S(RS-FN:1)
                 END-IF
              ELSE
                 ADD 1 TO RS-FN
                 MOVE RS-FMT-X(RS-FJ:1) TO RS-FMT-S(RS-FN:1)
              END-IF
           END-PERFORM
           IF RS-FN = 0
              MOVE "0" TO RS-FMT-S(1:1)
              MOVE 1 TO RS-FN
           END-IF
           MOVE RS-FN TO RS-FMT-SLEN.

       RS-BUILD-OUTPUT.
           PERFORM RS-OUT-RESET
           MOVE "{" TO RS-LIT
           PERFORM RS-OUT-LIT
           MOVE '"route_name":' TO RS-LIT
           PERFORM RS-OUT-LIT
           MOVE SPACES TO RS-STR
           IF RS-ROUTE-NAMELEN > 0
              MOVE RS-ROUTE-NAME(1:RS-ROUTE-NAMELEN)
                TO RS-STR(1:RS-ROUTE-NAMELEN)
           END-IF
           MOVE RS-ROUTE-NAMELEN TO RS-STRLEN
           PERFORM RS-OUT-STR
           MOVE ',"config_dir":' TO RS-LIT
           PERFORM RS-OUT-LIT
           MOVE SPACES TO RS-STR
           IF RS-CONFIGLEN > 0
              MOVE RS-CONFIG(1:RS-CONFIGLEN)
                TO RS-STR(1:RS-CONFIGLEN)
           END-IF
           MOVE RS-CONFIGLEN TO RS-STRLEN
           PERFORM RS-OUT-STR
           MOVE ',"route":' TO RS-LIT
           PERFORM RS-OUT-LIT
           IF RS-OUTLEN + RS-ROUTE-CANONLEN > RS-OUTMAX
              MOVE 1 TO RS-FAIL
              MOVE "resource_limit: canonical settings too large"
                TO RS-ERR
              EXIT PARAGRAPH
           END-IF
           IF RS-ROUTE-CANONLEN > 0
              MOVE RS-ROUTE-CANON(1:RS-ROUTE-CANONLEN)
                TO RS-OUT(RS-OUTLEN + 1:RS-ROUTE-CANONLEN)
              ADD RS-ROUTE-CANONLEN TO RS-OUTLEN
           END-IF
           MOVE ',"system_prompt":' TO RS-LIT
           PERFORM RS-OUT-LIT
           MOVE RS-SYS-PRESENT TO RS-OPT-STATE
           IF RS-SYS-PRESENT = 1
              MOVE RS-SYS(1:RS-SYS-LEN) TO RS-STR(1:RS-SYS-LEN)
              MOVE RS-SYS-LEN TO RS-STRLEN
           END-IF
           PERFORM RS-OUT-OPT-STR
           MOVE ',"view":' TO RS-LIT
           PERFORM RS-OUT-LIT
           IF RS-VIEW-PRESENT = 1
              PERFORM RS-OUT-VIEW
           ELSE
              MOVE "null" TO RS-LIT
              PERFORM RS-OUT-LIT
           END-IF
           MOVE ',"view_keys":[' TO RS-LIT
           PERFORM RS-OUT-LIT
           PERFORM VARYING RS-I FROM 1 BY 1
              UNTIL RS-I > RS-KEY-COUNT
              IF RS-I > 1
                 MOVE "," TO RS-LIT
                 PERFORM RS-OUT-LIT
              END-IF
              MOVE SPACES TO RS-STR
              MOVE RS-KY-LEN(RS-I) TO RS-STRLEN
              IF RS-KY-LEN(RS-I) > 0
                 MOVE RS-KY-TEXT(RS-I)(1:RS-KY-LEN(RS-I))
                   TO RS-STR(1:RS-KY-LEN(RS-I))
              END-IF
              PERFORM RS-OUT-STR
           END-PERFORM
           MOVE "]" TO RS-LIT
           PERFORM RS-OUT-LIT
           MOVE ',"limits":' TO RS-LIT
           PERFORM RS-OUT-LIT
           IF RS-LIMITS-PRESENT = 1
              PERFORM RS-OUT-LIMITS
           ELSE
              MOVE "null" TO RS-LIT
              PERFORM RS-OUT-LIT
           END-IF
           MOVE ',"stop":' TO RS-LIT
           PERFORM RS-OUT-LIT
           IF RS-STOP-PRESENT = 1
              PERFORM RS-OUT-STOP
           ELSE
              MOVE "null" TO RS-LIT
              PERFORM RS-OUT-LIT
           END-IF
           MOVE ',"subagents":[' TO RS-LIT
           PERFORM RS-OUT-LIT
           PERFORM VARYING RS-I FROM 1 BY 1
              UNTIL RS-I > RS-OFFER-COUNT
              IF RS-I > 1
                 MOVE "," TO RS-LIT
                 PERFORM RS-OUT-LIT
              END-IF
              MOVE '{"route":' TO RS-LIT
              PERFORM RS-OUT-LIT
              MOVE SPACES TO RS-STR
              MOVE RS-OF-ROUTELEN(RS-I) TO RS-STRLEN
              IF RS-OF-ROUTELEN(RS-I) > 0
                 MOVE RS-OF-ROUTE(RS-I)(1:RS-OF-ROUTELEN(RS-I))
                   TO RS-STR(1:RS-OF-ROUTELEN(RS-I))
              END-IF
              PERFORM RS-OUT-STR
              MOVE ',"words":' TO RS-LIT
              PERFORM RS-OUT-LIT
              MOVE SPACES TO RS-STR
              MOVE RS-OF-WORDSLEN(RS-I) TO RS-STRLEN
              IF RS-OF-WORDSLEN(RS-I) > 0
                 MOVE RS-OF-WORDS(RS-I)(1:RS-OF-WORDSLEN(RS-I))
                   TO RS-STR(1:RS-OF-WORDSLEN(RS-I))
              END-IF
              PERFORM RS-OUT-STR
              MOVE "}" TO RS-LIT
              PERFORM RS-OUT-LIT
           END-PERFORM
           MOVE "]" TO RS-LIT
           PERFORM RS-OUT-LIT
           MOVE ',"specialists":[' TO RS-LIT
           PERFORM RS-OUT-LIT
           PERFORM VARYING RS-I FROM 1 BY 1
              UNTIL RS-I > RS-SPEC-COUNT
              IF RS-I > 1
                 MOVE "," TO RS-LIT
                 PERFORM RS-OUT-LIT
              END-IF
              MOVE '{"role":' TO RS-LIT
              PERFORM RS-OUT-LIT
              MOVE SPACES TO RS-STR
              MOVE RS-SP-ROLELEN(RS-I) TO RS-STRLEN
              IF RS-SP-ROLELEN(RS-I) > 0
                 MOVE RS-SP-ROLE(RS-I)(1:RS-SP-ROLELEN(RS-I))
                   TO RS-STR(1:RS-SP-ROLELEN(RS-I))
              END-IF
              PERFORM RS-OUT-STR
              MOVE ',"summary":' TO RS-LIT
              PERFORM RS-OUT-LIT
              MOVE SPACES TO RS-STR
              MOVE RS-SP-SUMMARYLEN(RS-I) TO RS-STRLEN
              IF RS-SP-SUMMARYLEN(RS-I) > 0
                 MOVE RS-SP-SUMMARY(RS-I)
                   (1:RS-SP-SUMMARYLEN(RS-I))
                   TO RS-STR(1:RS-SP-SUMMARYLEN(RS-I))
              END-IF
              PERFORM RS-OUT-STR
              MOVE ',"routes":[' TO RS-LIT
              PERFORM RS-OUT-LIT
              PERFORM VARYING RS-J FROM 1 BY 1
                 UNTIL RS-J > RS-SP-ROUTES-COUNT(RS-I)
                 IF RS-J > 1
                    MOVE "," TO RS-LIT
                    PERFORM RS-OUT-LIT
                 END-IF
                 MOVE SPACES TO RS-STR
                 MOVE RS-SP-RT-LEN(RS-I, RS-J) TO RS-STRLEN
                 IF RS-SP-RT-LEN(RS-I, RS-J) > 0
                    MOVE RS-SP-RT-TEXT(RS-I, RS-J)
                      (1:RS-SP-RT-LEN(RS-I, RS-J))
                      TO RS-STR(1:RS-SP-RT-LEN(RS-I, RS-J))
                 END-IF
                 PERFORM RS-OUT-STR
              END-PERFORM
              MOVE "]" TO RS-LIT
              PERFORM RS-OUT-LIT
              MOVE ',"preferred_route":' TO RS-LIT
              PERFORM RS-OUT-LIT
              MOVE RS-SP-PREF-PRESENT(RS-I) TO RS-OPT-STATE
              MOVE SPACES TO RS-STR
              MOVE RS-SP-PREF-LEN(RS-I) TO RS-STRLEN
              IF RS-SP-PREF-LEN(RS-I) > 0
                 MOVE RS-SP-PREF(RS-I)(1:RS-SP-PREF-LEN(RS-I))
                   TO RS-STR(1:RS-SP-PREF-LEN(RS-I))
              END-IF
              PERFORM RS-OUT-OPT-STR
              MOVE ',"preferred_effort":' TO RS-LIT
              PERFORM RS-OUT-LIT
              MOVE RS-SP-EFF-PRESENT(RS-I) TO RS-OPT-STATE
              MOVE SPACES TO RS-STR
              MOVE RS-SP-EFF-LEN(RS-I) TO RS-STRLEN
              IF RS-SP-EFF-LEN(RS-I) > 0
                 MOVE RS-SP-EFF(RS-I)(1:RS-SP-EFF-LEN(RS-I))
                   TO RS-STR(1:RS-SP-EFF-LEN(RS-I))
              END-IF
              PERFORM RS-OUT-OPT-STR
              MOVE ',"can_read":' TO RS-LIT
              PERFORM RS-OUT-LIT
              MOVE RS-SP-CAN-READ(RS-I) TO RS-BOOL
              PERFORM RS-OUT-BOOL
              MOVE ',"can_write":' TO RS-LIT
              PERFORM RS-OUT-LIT
              MOVE RS-SP-CAN-WRITE(RS-I) TO RS-BOOL
              PERFORM RS-OUT-BOOL
              MOVE ',"web":' TO RS-LIT
              PERFORM RS-OUT-LIT
              MOVE RS-SP-WEB(RS-I) TO RS-BOOL
              PERFORM RS-OUT-BOOL
              MOVE ',"search":' TO RS-LIT
              PERFORM RS-OUT-LIT
              MOVE RS-SP-SEARCH(RS-I) TO RS-BOOL
              PERFORM RS-OUT-BOOL
              MOVE ',"max_requests":' TO RS-LIT
              PERFORM RS-OUT-LIT
              MOVE RS-SP-REQ(RS-I) TO RS-VAL
              PERFORM RS-OUT-INT
              MOVE ',"max_tool_calls":' TO RS-LIT
              PERFORM RS-OUT-LIT
              MOVE RS-SP-TOOL(RS-I) TO RS-VAL
              PERFORM RS-OUT-INT
              MOVE ',"max_wall_seconds":' TO RS-LIT
              PERFORM RS-OUT-LIT
              MOVE RS-SP-WALL(RS-I) TO RS-VAL
              PERFORM RS-OUT-INT
              MOVE ',"max_concurrency":' TO RS-LIT
              PERFORM RS-OUT-LIT
              MOVE RS-SP-CONC(RS-I) TO RS-VAL
              PERFORM RS-OUT-INT
              MOVE "}" TO RS-LIT
              PERFORM RS-OUT-LIT
           END-PERFORM
           MOVE "]" TO RS-LIT
           PERFORM RS-OUT-LIT
           MOVE ',"delegate_roles":' TO RS-LIT
           PERFORM RS-OUT-LIT
           MOVE RS-DEL-COUNT TO RS-ARR-COUNT
           MOVE RS-DELS TO RS-ARR
           PERFORM RS-OUT-ARR
           MOVE ',"auto_delegate":' TO RS-LIT
           PERFORM RS-OUT-LIT
           MOVE RS-AUTO TO RS-BOOL
           PERFORM RS-OUT-BOOL
           MOVE ',"delegation":' TO RS-LIT
           PERFORM RS-OUT-LIT
           MOVE SPACES TO RS-STR
           IF RS-DELEGATIONLEN > 0
              MOVE RS-DELEGATION(1:RS-DELEGATIONLEN)
                TO RS-STR(1:RS-DELEGATIONLEN)
           END-IF
           MOVE RS-DELEGATIONLEN TO RS-STRLEN
           PERFORM RS-OUT-STR
           MOVE ',"allow_project_roles":' TO RS-LIT
           PERFORM RS-OUT-LIT
           MOVE RS-ALLOW-COUNT TO RS-ARR-COUNT
           MOVE RS-ALLOWS TO RS-ARR
           PERFORM RS-OUT-ARR
           MOVE ',"web":false,"search":null,"clarify":false' TO RS-LIT
           PERFORM RS-OUT-LIT
           MOVE ',"mcp":[]' TO RS-LIT
           PERFORM RS-OUT-LIT
           MOVE ',"custom_tools":[]' TO RS-LIT
           PERFORM RS-OUT-LIT
           MOVE ',"tool_guidance_enabled":' TO RS-LIT
           PERFORM RS-OUT-LIT
           MOVE RS-GUIDANCE TO RS-BOOL
           PERFORM RS-OUT-BOOL
           MOVE ',"origin":' TO RS-LIT
           PERFORM RS-OUT-LIT
           IF RS-FROM NOT = "user" AND RS-LIKE-PRESENT = 1
              MOVE '{"from":' TO RS-LIT
              PERFORM RS-OUT-LIT
              MOVE SPACES TO RS-STR
              MOVE RS-FROM-LEN TO RS-STRLEN
              IF RS-FROM-LEN > 0
                 MOVE RS-FROM(1:RS-FROM-LEN)
                   TO RS-STR(1:RS-FROM-LEN)
              END-IF
              PERFORM RS-OUT-STR
              MOVE ',"like":' TO RS-LIT
              PERFORM RS-OUT-LIT
              MOVE SPACES TO RS-STR
              MOVE RS-LIKE-LEN TO RS-STRLEN
              IF RS-LIKE-LEN > 0
                 MOVE RS-LIKE(1:RS-LIKE-LEN)
                   TO RS-STR(1:RS-LIKE-LEN)
              END-IF
              PERFORM RS-OUT-STR
              MOVE "}" TO RS-LIT
              PERFORM RS-OUT-LIT
           ELSE
              MOVE "null" TO RS-LIT
              PERFORM RS-OUT-LIT
           END-IF
           MOVE ',"excluded_subagent_routes":[' TO RS-LIT
           PERFORM RS-OUT-LIT
           PERFORM VARYING RS-I FROM 1 BY 1
              UNTIL RS-I > RS-EXCL-COUNT
              IF RS-I > 1
                 MOVE "," TO RS-LIT
                 PERFORM RS-OUT-LIT
              END-IF
              MOVE "[" TO RS-LIT
              PERFORM RS-OUT-LIT
              MOVE SPACES TO RS-STR
              MOVE RS-EX-ROUTELEN(RS-I) TO RS-STRLEN
              IF RS-EX-ROUTELEN(RS-I) > 0
                 MOVE RS-EX-ROUTE(RS-I)(1:RS-EX-ROUTELEN(RS-I))
                   TO RS-STR(1:RS-EX-ROUTELEN(RS-I))
              END-IF
              PERFORM RS-OUT-STR
              MOVE "," TO RS-LIT
              PERFORM RS-OUT-LIT
              MOVE SPACES TO RS-STR
              MOVE RS-EX-REASONLEN(RS-I) TO RS-STRLEN
              IF RS-EX-REASONLEN(RS-I) > 0
                 MOVE RS-EX-REASON(RS-I)(1:RS-EX-REASONLEN(RS-I))
                   TO RS-STR(1:RS-EX-REASONLEN(RS-I))
              END-IF
              PERFORM RS-OUT-STR
              MOVE "]" TO RS-LIT
              PERFORM RS-OUT-LIT
           END-PERFORM
           MOVE "]}" TO RS-LIT
           PERFORM RS-OUT-LIT.

       RS-OUT-VIEW.
           MOVE '{"read":[' TO RS-LIT
           PERFORM RS-OUT-LIT
           PERFORM VARYING RS-I FROM 1 BY 1
              UNTIL RS-I > RS-VIEW-READ-COUNT
              IF RS-I > 1
                 MOVE "," TO RS-LIT
                 PERFORM RS-OUT-LIT
              END-IF
              MOVE SPACES TO RS-STR
              IF RS-VR-LEN(RS-I) = 1 AND RS-VR-TEXT(RS-I)(1:1) = "."
                 MOVE RS-HERE(1:RS-HERELEN)
                   TO RS-STR(1:RS-HERELEN)
                 MOVE RS-HERELEN TO RS-STRLEN
              ELSE
                 MOVE RS-VR-LEN(RS-I) TO RS-STRLEN
                 IF RS-VR-LEN(RS-I) > 0
                    MOVE RS-VR-TEXT(RS-I)(1:RS-VR-LEN(RS-I))
                      TO RS-STR(1:RS-VR-LEN(RS-I))
                 END-IF
              END-IF
              PERFORM RS-OUT-STR
           END-PERFORM
           MOVE '],"write":[' TO RS-LIT
           PERFORM RS-OUT-LIT
           PERFORM VARYING RS-I FROM 1 BY 1
              UNTIL RS-I > RS-VIEW-WRITE-COUNT
              IF RS-I > 1
                 MOVE "," TO RS-LIT
                 PERFORM RS-OUT-LIT
              END-IF
              MOVE SPACES TO RS-STR
              IF RS-VW-LEN(RS-I) = 1 AND RS-VW-TEXT(RS-I)(1:1) = "."
                 MOVE RS-HERE(1:RS-HERELEN)
                   TO RS-STR(1:RS-HERELEN)
                 MOVE RS-HERELEN TO RS-STRLEN
              ELSE
                 MOVE RS-VW-LEN(RS-I) TO RS-STRLEN
                 IF RS-VW-LEN(RS-I) > 0
                    MOVE RS-VW-TEXT(RS-I)(1:RS-VW-LEN(RS-I))
                      TO RS-STR(1:RS-VW-LEN(RS-I))
                 END-IF
              END-IF
              PERFORM RS-OUT-STR
           END-PERFORM
           MOVE '],"timeout_seconds":' TO RS-LIT
           PERFORM RS-OUT-LIT
           MOVE RS-VIEW-TIMEOUT TO RS-VAL
           PERFORM RS-OUT-INT
           MOVE ',"max_output_bytes":' TO RS-LIT
           PERFORM RS-OUT-LIT
           MOVE RS-VIEW-MAXOUT TO RS-VAL
           PERFORM RS-OUT-INT
           MOVE "}" TO RS-LIT
           PERFORM RS-OUT-LIT.

       RS-OUT-LIMITS.
           MOVE '{"max_requests":' TO RS-LIT
           PERFORM RS-OUT-LIT
           MOVE RS-LIM-REQ TO RS-VAL
           PERFORM RS-OUT-INT
           MOVE ',"max_tool_calls":' TO RS-LIT
           PERFORM RS-OUT-LIT
           MOVE RS-LIM-TOOL TO RS-VAL
           PERFORM RS-OUT-INT
           MOVE ',"max_wall_seconds":' TO RS-LIT
           PERFORM RS-OUT-LIT
           MOVE RS-LIM-WALL TO RS-VAL
           PERFORM RS-OUT-INT
           MOVE ',"max_subagent_requests":' TO RS-LIT
           PERFORM RS-OUT-LIT
           MOVE RS-LIM-SUBREQ TO RS-VAL
           PERFORM RS-OUT-INT
           MOVE ',"max_searches":' TO RS-LIT
           PERFORM RS-OUT-LIT
           MOVE RS-LIM-SEARCH TO RS-VAL
           PERFORM RS-OUT-INT
           MOVE ',"max_subagent_concurrency":' TO RS-LIT
           PERFORM RS-OUT-LIT
           MOVE RS-LIM-CONC TO RS-VAL
           PERFORM RS-OUT-INT
           MOVE "}" TO RS-LIT
           PERFORM RS-OUT-LIT.

       RS-OUT-STOP.
           MOVE '{"warn_usd":' TO RS-LIT
           PERFORM RS-OUT-LIT
           MOVE SPACES TO RS-STR
           MOVE RS-STOP-WARNLEN TO RS-STRLEN
           IF RS-STOP-WARNLEN > 0
              MOVE RS-STOP-WARN(1:RS-STOP-WARNLEN)
                TO RS-STR(1:RS-STOP-WARNLEN)
           END-IF
           PERFORM RS-OUT-STR
           MOVE ',"stop_usd":' TO RS-LIT
           PERFORM RS-OUT-LIT
           MOVE SPACES TO RS-STR
           MOVE RS-STOP-USDLEN TO RS-STRLEN
           IF RS-STOP-USDLEN > 0
              MOVE RS-STOP-USD(1:RS-STOP-USDLEN)
                TO RS-STR(1:RS-STOP-USDLEN)
           END-IF
           PERFORM RS-OUT-STR
           MOVE "}" TO RS-LIT
           PERFORM RS-OUT-LIT.

       RS-OUT-ARR.
           MOVE "[" TO RS-LIT
           PERFORM RS-OUT-LIT
           PERFORM VARYING RS-I FROM 1 BY 1
              UNTIL RS-I > RS-ARR-COUNT
              IF RS-I > 1
                 MOVE "," TO RS-LIT
                 PERFORM RS-OUT-LIT
              END-IF
              MOVE SPACES TO RS-STR
              MOVE RS-AR-LEN(RS-I) TO RS-STRLEN
              IF RS-AR-LEN(RS-I) > 0
                 MOVE RS-AR-TEXT(RS-I)(1:RS-AR-LEN(RS-I))
                   TO RS-STR(1:RS-AR-LEN(RS-I))
              END-IF
              PERFORM RS-OUT-STR
           END-PERFORM
           MOVE "]" TO RS-LIT
           PERFORM RS-OUT-LIT.

       RS-OUT-RESET.
           MOVE 0 TO RS-OUTLEN
           MOVE SPACES TO RS-OUT.

       RS-OUT-RAW.
           IF RS-OUTLEN + RS-STRLEN > RS-OUTMAX
              MOVE 1 TO RS-FAIL
              MOVE "resource_limit: canonical settings too large"
                TO RS-ERR
              EXIT PARAGRAPH
           END-IF
           IF RS-STRLEN > 0
              MOVE RS-STR(1:RS-STRLEN)
                TO RS-OUT(RS-OUTLEN + 1:RS-STRLEN)
              ADD RS-STRLEN TO RS-OUTLEN
           END-IF.

       RS-OUT-LIT.
           MOVE 0 TO RS-LITLEN
           PERFORM VARYING RS-OUT-J FROM 8192 BY -1
              UNTIL RS-OUT-J < 1
              IF RS-LIT(RS-OUT-J:1) NOT = SPACE
                 MOVE RS-OUT-J TO RS-LITLEN
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF RS-LITLEN = 0
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO RS-STR
           MOVE RS-LIT(1:RS-LITLEN) TO RS-STR(1:RS-LITLEN)
           MOVE RS-LITLEN TO RS-STRLEN
           PERFORM RS-OUT-RAW.

       RS-OUT-STR.
           CALL "JSON-ESCAPE" USING RS-STR RS-STRLEN RS-ESC
             RS-ESC-MAX RS-ESCLEN RS-JERR
           IF RS-JERR NOT = SPACES
              MOVE 1 TO RS-FAIL
              MOVE "resource_limit: canonical settings too large"
                TO RS-ERR
              EXIT PARAGRAPH
           END-IF
           IF RS-OUTLEN + RS-ESCLEN + 2 > RS-OUTMAX
              MOVE 1 TO RS-FAIL
              MOVE "resource_limit: canonical settings too large"
                TO RS-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE '"' TO RS-OUT(RS-OUTLEN + 1:1)
           ADD 1 TO RS-OUTLEN
           IF RS-ESCLEN > 0
              MOVE RS-ESC(1:RS-ESCLEN)
                TO RS-OUT(RS-OUTLEN + 1:RS-ESCLEN)
              ADD RS-ESCLEN TO RS-OUTLEN
           END-IF
           MOVE '"' TO RS-OUT(RS-OUTLEN + 1:1)
           ADD 1 TO RS-OUTLEN.

       RS-OUT-INT.
           MOVE RS-VAL TO RS-FMT-VAL
           PERFORM RS-FMT-NUM
           MOVE SPACES TO RS-STR
           IF RS-FMT-SLEN > 0
              MOVE RS-FMT-S(1:RS-FMT-SLEN)
                TO RS-STR(1:RS-FMT-SLEN)
           END-IF
           MOVE RS-FMT-SLEN TO RS-STRLEN
           PERFORM RS-OUT-RAW.

       RS-OUT-BOOL.
           IF RS-BOOL = 1
              MOVE "true" TO RS-LIT
           ELSE
              MOVE "false" TO RS-LIT
           END-IF
           PERFORM RS-OUT-LIT.

       RS-OUT-OPT-STR.
           IF RS-OPT-STATE = 1
              PERFORM RS-OUT-STR
           ELSE
              MOVE "null" TO RS-LIT
              PERFORM RS-OUT-LIT
           END-IF.

       RS-TRIM-READY-NOTE.
           MOVE 0 TO RM-READY-NOTELEN
           PERFORM VARYING RS-AJ FROM 512 BY -1 UNTIL RS-AJ < 1
              IF RM-READY-NOTE(RS-AJ:1) NOT = SPACE
                 MOVE RS-AJ TO RM-READY-NOTELEN
                 EXIT PERFORM
              END-IF
           END-PERFORM.

       RS-APPEND-READY-NOTE.
           MOVE 0 TO RS-N
           PERFORM VARYING RS-AJ FROM 512 BY -1 UNTIL RS-AJ < 1
              IF RM-READY-NOTE(RS-AJ:1) NOT = SPACE
                 MOVE RS-AJ TO RS-N
                 EXIT PERFORM
              END-IF
           END-PERFORM
           MOVE SPACES TO RS-STR
           MOVE RS-LIT(1:8192) TO RS-STR(1:8192)
           MOVE 0 TO RS-STRLEN
           PERFORM VARYING RS-AJ FROM 8192 BY -1 UNTIL RS-AJ < 1
              IF RS-STR(RS-AJ:1) NOT = SPACE
                 MOVE RS-AJ TO RS-STRLEN
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF RS-N + RS-STRLEN <= 512 AND RS-STRLEN > 0
              MOVE RS-STR(1:RS-STRLEN)
                TO RM-READY-NOTE(RS-N + 1:RS-STRLEN)
           END-IF.

       RS-END-INIT.
           EXIT.
       END PROGRAM ROLE-SETTINGS-PROGRAM.
