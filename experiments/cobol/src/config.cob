       IDENTIFICATION DIVISION.
       PROGRAM-ID. CONFIG.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 CF-JSON PIC X(4194304).
       01 CF-JSONLEN PIC S9(9) COMP-5.
       01 CF-ROOT PIC S9(9) COMP-5.
       01 CF-NODE PIC S9(9) COMP-5.
       01 CF-CHILD PIC S9(9) COMP-5.
       01 CF-ITEM PIC S9(9) COMP-5.
       01 CF-KEY PIC X(256).
       01 CF-KEYLEN PIC S9(9) COMP-5.
       01 CF-KEY2 PIC X(256).
       01 CF-KEY2LEN PIC S9(9) COMP-5.
       01 CF-STR PIC X(1048576).
       01 CF-STRLEN PIC S9(9) COMP-5.
       01 CF-STR2 PIC X(4096).
       01 CF-STR2LEN PIC S9(9) COMP-5.
       01 CF-ESC PIC X(4194304).
       01 CF-ESCLEN PIC S9(9) COMP-5.
       01 CF-RAW PIC X(4194304).
       01 CF-RAWLEN PIC S9(9) COMP-5.
       01 CF-ERR PIC X(512).
       01 CF-JERR PIC X(32).
       01 CF-JERRPOS PIC S9(9) COMP-5.
       01 CF-FAIL PIC S9(4) COMP-5.
       01 CF-TYPE PIC S9(9) COMP-5.
       01 CF-OK PIC S9(9) COMP-5.
       01 CF-VAL PIC S9(18) COMP-5.
       01 CF-I PIC S9(9) COMP-5.
       01 CF-OI PIC S9(9) COMP-5.
       01 CF-OCNT PIC S9(9) COMP-5.
       01 CF-TI PIC S9(9) COMP-5.
       01 CF-TCNT PIC S9(9) COMP-5.
       01 CF-RI PIC S9(9) COMP-5.
       01 CF-RCNT PIC S9(9) COMP-5.
       01 CF-VI PIC S9(9) COMP-5.
       01 CF-VCNT PIC S9(9) COMP-5.
       01 CF-PI PIC S9(9) COMP-5.
       01 CF-PCNT PIC S9(9) COMP-5.
       01 CF-CI PIC S9(9) COMP-5.
       01 CF-CCNT PIC S9(9) COMP-5.
       01 CF-QI PIC S9(9) COMP-5.
       01 CF-QCNT PIC S9(9) COMP-5.
       01 CF-J PIC S9(9) COMP-5.
       01 CF-K PIC S9(9) COMP-5.
       01 CF-CNT PIC S9(9) COMP-5.
       01 CF-N PIC S9(9) COMP-5.
       01 CF-CH PIC X.
       01 CF-ORD PIC S9(9) COMP-5.
       01 CF-TMP PIC X(1024).
       01 CF-TMPLEN PIC S9(9) COMP-5.
       01 CF-OUT PIC X(4194304).
       01 CF-OUTLEN PIC S9(9) COMP-5.
       01 CF-OUTMAX PIC S9(9) COMP-5 VALUE 4194304.
       01 CF-FMT-D PIC Z(17)9.
       01 CF-FMT-X PIC X(18).
       01 CF-FMT-S PIC X(32).
       01 CF-FMT-SLEN PIC S9(9) COMP-5.
       01 CF-NUM PIC S9(18) COMP-5.
       01 CF-PRESENT PIC S9(4) COMP-5.
       01 CF-FLAG PIC S9(4) COMP-5.
       01 CF-NODE2 PIC S9(9) COMP-5.
       01 CF-NODE3 PIC S9(9) COMP-5.
       01 CF-SAVE1 PIC S9(9) COMP-5.
       01 CF-SAVE2 PIC S9(9) COMP-5.
       01 CF-PATH-BUF PIC X(4096).
       01 CF-PATH-LEN PIC S9(9) COMP-5.
       01 CF-HAS-SLASH PIC S9(4) COMP-5.
       01 CF-DOTDOT PIC S9(4) COMP-5.
       01 CF-DATE-OK PIC S9(4) COMP-5.
       01 CF-DATE-STR PIC X(64).
       01 CF-DATE-LEN PIC S9(9) COMP-5.
       01 CF-PICOS PIC S9(30) COMP-3.
       01 CF-PICOS2 PIC S9(30) COMP-3.
       01 CF-USD-OK PIC S9(4) COMP-5.
       01 CF-USD-ERR PIC X(256).
       01 CF-USD-TEXT PIC X(256).
       01 CF-USD-TEXTLEN PIC S9(9) COMP-5.
       01 CF-USD-INT PIC X(256).
       01 CF-USD-INTLEN PIC S9(9) COMP-5.
       01 CF-USD-FRAC PIC X(256).
       01 CF-USD-FRACLEN PIC S9(9) COMP-5.
       01 CF-USD-EXP PIC S9(9) COMP-5.
       01 CF-USD-K PIC S9(9) COMP-5.
       01 CF-USD-EXPPRES PIC S9(4) COMP-5.
       01 CF-USD-NEG PIC S9(4) COMP-5.
       01 CF-USD-DIGITS PIC X(512).
       01 CF-USD-DIGITSLEN PIC S9(9) COMP-5.
       01 CF-USD-I PIC S9(9) COMP-5.
       01 CF-USD-SHIFT PIC S9(9) COMP-5.
       01 CF-USD-DROP PIC S9(9) COMP-5.
       01 CF-USD-KEEP PIC S9(9) COMP-5.
       01 CF-USD-DROP-NZ PIC S9(4) COMP-5.
       01 CF-USD-CH PIC X.
       01 CF-USD-ORD PIC S9(9) COMP-5.
       01 CF-USD-PART PIC X(256).
       01 CF-USD-PARTLEN PIC S9(9) COMP-5.
       01 CF-USD-SCALE PIC S9(9) COMP-5.
       01 CF-ROUTE-NODE PIC S9(9) COMP-5.
       01 CF-R-BASE-PRESENT PIC S9(4) COMP-5.
       01 CF-R-MODEL-PRESENT PIC S9(4) COMP-5.
       01 CF-R-BILLING-PRESENT PIC S9(4) COMP-5.
       01 CF-R-BASE PIC X(4096).
       01 CF-R-BASELEN PIC S9(9) COMP-5.
       01 CF-R-MODEL PIC X(512).
       01 CF-R-MODELLEN PIC S9(9) COMP-5.
       01 CF-R-BILLING PIC X(16).
       01 CF-R-BILLINGLEN PIC S9(9) COMP-5.
       01 CF-R-CLAUDE PIC X(4096).
       01 CF-R-CLAUDELEN PIC S9(9) COMP-5.
       01 CF-R-CLAUDE-PRESENT PIC S9(4) COMP-5.
       01 CF-R-EXPMODEL PIC X(512).
       01 CF-R-EXPMODELLEN PIC S9(9) COMP-5.
       01 CF-R-EXPMODEL-PRESENT PIC S9(4) COMP-5.
       01 CF-R-PROVONLY.
          05 CF-R-PO OCCURS 64.
             10 CF-R-PO-TEXT PIC X(256).
             10 CF-R-PO-LEN PIC S9(9) COMP-5.
       01 CF-R-PROVONLY-COUNT PIC S9(9) COMP-5.
       01 CF-R-EXPPROV PIC X(256).
       01 CF-R-EXPPROVLEN PIC S9(9) COMP-5.
       01 CF-R-EXPPROV-PRESENT PIC S9(4) COMP-5.
       01 CF-R-CRED PIC X(4096).
       01 CF-R-CREDLEN PIC S9(9) COMP-5.
       01 CF-R-CRED-PRESENT PIC S9(4) COMP-5.
       01 CF-R-CREDITS PIC X(64).
       01 CF-R-CREDITSLEN PIC S9(9) COMP-5.
       01 CF-R-CREDITS-PRESENT PIC S9(4) COMP-5.
       01 CF-R-EFFORT PIC X(64).
       01 CF-R-EFFORTLEN PIC S9(9) COMP-5.
       01 CF-R-EFFORT-PRESENT PIC S9(4) COMP-5.
       01 CF-R-EFFORTS.
          05 CF-R-EF OCCURS 64.
             10 CF-R-EF-TEXT PIC X(64).
             10 CF-R-EF-LEN PIC S9(9) COMP-5.
       01 CF-R-EFFORTS-COUNT PIC S9(9) COMP-5.
       01 CF-R-TIER PIC X(32).
       01 CF-R-TIERLEN PIC S9(9) COMP-5.
       01 CF-R-TIER-PRESENT PIC S9(4) COMP-5.
       01 CF-R-MAXTOK PIC S9(18) COMP-5.
       01 CF-R-MAXTOK-PRESENT PIC S9(4) COMP-5.
       01 CF-R-STREAM PIC S9(4) COMP-5.
       01 CF-R-DISCACHE PIC S9(4) COMP-5.
       01 CF-R-PROMPTCACHE PIC S9(4) COMP-5.
       01 CF-R-REQUEST-NODE PIC S9(9) COMP-5.
       01 CF-R-REQUEST-PRESENT PIC S9(4) COMP-5.
       01 CF-R-REQUEST-COUNT PIC S9(9) COMP-5.
       01 CF-R-TIMEOUT PIC S9(18) COMP-5.
       01 CF-R-CONTEXT PIC S9(18) COMP-5.
       01 CF-R-CONTEXT-PRESENT PIC S9(4) COMP-5.
       01 CF-R-SHORTEN PIC S9(18) COMP-5.
       01 CF-R-SHORTEN-PRESENT PIC S9(4) COMP-5.
       01 CF-R-GOODFOR PIC X(1024).
       01 CF-R-GOODFORLEN PIC S9(9) COMP-5.
       01 CF-R-GOODFOR-PRESENT PIC S9(4) COMP-5.
       01 CF-R-PRICE-NODE PIC S9(9) COMP-5.
       01 CF-R-PRICE-PRESENT PIC S9(4) COMP-5.
       01 CF-SYSTEM PIC X(1048576).
       01 CF-SYSTEMLEN PIC S9(9) COMP-5.
       01 CF-SYSTEM-PRESENT PIC S9(4) COMP-5.
       01 CF-AUTH-ALLOW PIC S9(4) COMP-5.
       01 CF-AUTH-PRESENT PIC S9(4) COMP-5.
       01 CF-VIEW-PRESENT PIC S9(4) COMP-5.
       01 CF-VIEW-READS.
          05 CF-VR OCCURS 32.
             10 CF-VR-TEXT PIC X(4096).
             10 CF-VR-LEN PIC S9(9) COMP-5.
       01 CF-VIEW-READ-COUNT PIC S9(9) COMP-5.
       01 CF-VIEW-WRITES.
          05 CF-VW OCCURS 32.
             10 CF-VW-TEXT PIC X(4096).
             10 CF-VW-LEN PIC S9(9) COMP-5.
       01 CF-VIEW-WRITE-COUNT PIC S9(9) COMP-5.
       01 CF-VIEW-TIMEOUT PIC S9(18) COMP-5.
       01 CF-VIEW-MAXOUT PIC S9(18) COMP-5.
       01 CF-LIMITS-PRESENT PIC S9(4) COMP-5.
       01 CF-L-MAXREQ PIC S9(18) COMP-5.
       01 CF-L-MAXTOOL PIC S9(18) COMP-5.
       01 CF-L-MAXWALL PIC S9(18) COMP-5.
       01 CF-L-MAXSUBREQ PIC S9(18) COMP-5.
       01 CF-L-MAXSEARCH PIC S9(18) COMP-5.
       01 CF-L-MAXCONC PIC S9(18) COMP-5.
       01 CF-STOPCFG-PRESENT PIC S9(4) COMP-5.
       01 CF-STOPCFG-WARN PIC X(64).
       01 CF-STOPCFG-WARNLEN PIC S9(9) COMP-5.
       01 CF-STOPCFG-STOPUSD PIC X(64).
       01 CF-STOPCFG-STOPUSDUSDLEN PIC S9(9) COMP-5.
       01 CF-PRICE-INUSD PIC X(64).
       01 CF-PRICE-INUSDLEN PIC S9(9) COMP-5.
       01 CF-PRICE-CACHED PIC X(64).
       01 CF-PRICE-CACHEDLEN PIC S9(9) COMP-5.
       01 CF-PRICE-CACHED-PRESENT PIC S9(4) COMP-5.
       01 CF-PRICE-CACHEWRITE PIC X(64).
       01 CF-PRICE-CACHEWRITELEN PIC S9(9) COMP-5.
       01 CF-PRICE-CACHEWRITE-PRESENT PIC S9(4) COMP-5.
       01 CF-PRICE-OUTUSD PIC X(64).
       01 CF-PRICE-OUTUSDLEN PIC S9(9) COMP-5.
       01 CF-PRICE-REQUSD PIC X(64).
       01 CF-PRICE-REQUSDLEN PIC S9(9) COMP-5.
       01 CF-PRICE-REQUSD-PRESENT PIC S9(4) COMP-5.
       01 CF-PRICE-NOTEUSD PIC X(1024).
       01 CF-PRICE-NOTEUSDUSDLEN PIC S9(9) COMP-5.
       01 CF-PRICE-NOTEUSD-PRESENT PIC S9(4) COMP-5.
       01 CF-PRICE-CHECKED PIC X(64).
       01 CF-PRICE-CHECKEDLEN PIC S9(9) COMP-5.
       01 CF-PRICE-COND-NODE PIC S9(9) COMP-5.
       01 CF-PRICE-COND-PRESENT PIC S9(4) COMP-5.
       01 CF-PRICE-COND-COUNT PIC S9(9) COMP-5.
       01 CF-PRICE-COND-ITEMS.
          05 CF-PC OCCURS 64.
             10 CF-PC-ABOVE PIC S9(18) COMP-5.
             10 CF-PC-ABOVE-PRESENT PIC S9(4) COMP-5.
             10 CF-PC-DAYS PIC X(1024).
             10 CF-PC-DAYSLEN PIC S9(9) COMP-5.
             10 CF-PC-HOURS PIC X(1024).
             10 CF-PC-HOURSLEN PIC S9(9) COMP-5.
             10 CF-PC-IN PIC X(64).
             10 CF-PC-INLEN PIC S9(9) COMP-5.
             10 CF-PC-IN-PRESENT PIC S9(4) COMP-5.
             10 CF-PC-CACHED PIC X(64).
             10 CF-PC-CACHEDLEN PIC S9(9) COMP-5.
             10 CF-PC-CACHED-PRESENT PIC S9(4) COMP-5.
             10 CF-PC-CACHEWRITE PIC X(64).
             10 CF-PC-CACHEWRITELEN PIC S9(9) COMP-5.
             10 CF-PC-CACHEWRITE-PRESENT PIC S9(4) COMP-5.
             10 CF-PC-OUT PIC X(64).
             10 CF-PC-OUTLEN PIC S9(9) COMP-5.
             10 CF-PC-OUT-PRESENT PIC S9(4) COMP-5.
       01 CF-PC-DAYS-NODE PIC S9(9) COMP-5.
       01 CF-PC-HOURS-NODE PIC S9(9) COMP-5.
       01 CF-PC-ITEM PIC S9(9) COMP-5.
       01 CF-PC-CHILD PIC S9(9) COMP-5.
       01 CF-PC-PAIR PIC S9(9) COMP-5.
       01 CF-WALK.
          05 CF-WK OCCURS 1024.
             10 CF-WK-NODE PIC S9(9) COMP-5.
       01 CF-WALK-TOP PIC S9(9) COMP-5.
       01 CF-WALK-NAME PIC X(256).
       01 CF-WALK-NAMELEN PIC S9(9) COMP-5.
       01 CF-LOOKS-KEY PIC S9(4) COMP-5.
       01 CF-KEY-NAME PIC X(256).
       01 CF-KEY-NAMELEN PIC S9(9) COMP-5.
       01 CF-KEY-LOWER PIC X(256).
       01 CF-KEY-LOWERLEN PIC S9(9) COMP-5.
       01 CF-PLAIN PIC X(256).
       01 CF-PLAINLEN PIC S9(9) COMP-5.
       01 CF-CH2 PIC X.
       01 CF-ORD2 PIC S9(9) COMP-5.
       01 CF-LOOPBACK PIC S9(4) COMP-5.
       01 CF-AUTH-NODE PIC S9(9) COMP-5.
       01 CF-VIEW-NODE PIC S9(9) COMP-5.
       01 CF-LIMITS-NODE PIC S9(9) COMP-5.
       01 CF-STOPCFG-NODE PIC S9(9) COMP-5.
       01 CF-ROUTE-PRESENT PIC S9(4) COMP-5.
       01 CF-FIELD-PRESENT PIC S9(4) COMP-5.
       01 CF-BILLING-OK PIC S9(4) COMP-5.
       01 CF-EFFORT-OK PIC S9(4) COMP-5.
       01 CF-REFUSES-EFFORTS PIC S9(4) COMP-5.
       01 CF-TEMP-STR PIC X(256).
       01 CF-TEMP-STRLEN PIC S9(9) COMP-5.
       01 CF-ALLOW-DISPATCH PIC S9(4) COMP-5.
       01 CF-WARN-PICOS PIC S9(30) COMP-3.
       01 CF-STOPCFG-PICOS PIC S9(30) COMP-3.
       01 CF-EMPTY PIC X VALUE SPACE.
       01 CF-SPACE PIC X(256) VALUE SPACES.
       LINKAGE SECTION.
       01 L-JSON PIC X(4194304).
       01 L-LEN PIC S9(9) COMP-5.
       01 L-EFFORT PIC X(64).
       01 L-EFFORTLEN PIC S9(9) COMP-5.
       01 L-STOP-WARN PIC X(64).
       01 L-STOP-WARNLEN PIC S9(9) COMP-5.
       01 L-STOP-USD PIC X(64).
       01 L-STOP-USDLEN PIC S9(9) COMP-5.
       01 L-CANON PIC X(4194304).
       01 L-CANONMAX PIC S9(9) COMP-5.
       01 L-CANONLEN PIC S9(9) COMP-5.
       01 L-ERR PIC X(512).
       PROCEDURE DIVISION.
       ENTRY "CONFIG-PARSE" USING L-JSON L-LEN L-CANON L-CANONMAX
             L-CANONLEN L-ERR.
           MOVE SPACES TO L-ERR
           MOVE 0 TO L-CANONLEN CF-FAIL
           MOVE 0 TO CF-ROUTE-PRESENT CF-SYSTEM-PRESENT
           MOVE 0 TO CF-AUTH-PRESENT CF-VIEW-PRESENT CF-LIMITS-PRESENT
           MOVE 0 TO CF-STOPCFG-PRESENT
           MOVE 1 TO CF-AUTH-ALLOW
           PERFORM CF-RESET-ROUTE
           PERFORM CF-RESET-VIEW
           PERFORM CF-RESET-LIMITS
           PERFORM CF-RESET-STOP
           MOVE L-JSON(1:L-LEN) TO CF-JSON(1:L-LEN)
           MOVE L-LEN TO CF-JSONLEN
           CALL "JSON-PARSE" USING CF-JSON CF-JSONLEN CF-ROOT
             CF-JERR CF-JERRPOS
           IF CF-ROOT = 0
              MOVE SPACES TO CF-ERR
              STRING
                "invalid config schema: invalid JSON" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE CF-ERR TO L-ERR
              GOBACK
           END-IF
           PERFORM CF-PARSE-CONFIG-OBJECT
           IF CF-FAIL = 1
              MOVE CF-ERR TO L-ERR
              GOBACK
           END-IF
           IF CF-ROUTE-PRESENT NOT = 1
              MOVE SPACES TO CF-ERR
              STRING "invalid config schema: missing field `route`"
                INTO CF-ERR
              END-STRING
              MOVE CF-ERR TO L-ERR
              GOBACK
           END-IF
           PERFORM CF-VALIDATE-CONFIG
           IF CF-FAIL = 1
              MOVE CF-ERR TO L-ERR
              GOBACK
           END-IF
           PERFORM CF-BUILD-CANONICAL
           IF CF-FAIL = 1
              MOVE CF-ERR TO L-ERR
              GOBACK
           END-IF
           IF CF-OUTLEN > L-CANONMAX
              MOVE SPACES TO L-ERR
              STRING "resource_limit: canonical config too large"
                INTO L-ERR
              END-STRING
              GOBACK
           END-IF
           MOVE CF-OUT(1:CF-OUTLEN) TO L-CANON(1:CF-OUTLEN)
           MOVE CF-OUTLEN TO L-CANONLEN
           GOBACK.

       ENTRY "CONFIG-ROUTE-PARSE" USING L-JSON L-LEN L-CANON
             L-CANONMAX L-CANONLEN L-ERR.
           MOVE SPACES TO L-ERR
           MOVE 0 TO L-CANONLEN CF-FAIL
           PERFORM CF-DO-ROUTE-PARSE
           IF CF-FAIL = 1
              MOVE CF-ERR TO L-ERR
              GOBACK
           END-IF
           IF CF-OUTLEN > L-CANONMAX
              MOVE SPACES TO L-ERR
              STRING "resource_limit: canonical route too large"
                INTO L-ERR
              END-STRING
              GOBACK
           END-IF
           MOVE CF-OUT(1:CF-OUTLEN) TO L-CANON(1:CF-OUTLEN)
           MOVE CF-OUTLEN TO L-CANONLEN
           GOBACK.

       ENTRY "CONFIG-ROUTE-PARSE-EFFORT" USING L-JSON L-LEN
             L-EFFORT L-EFFORTLEN L-CANON L-CANONMAX L-CANONLEN
             L-ERR.
           MOVE SPACES TO L-ERR
           MOVE 0 TO L-CANONLEN CF-FAIL
           PERFORM CF-DO-ROUTE-PARSE
           IF CF-FAIL = 1
              MOVE CF-ERR TO L-ERR
              GOBACK
           END-IF
      * Apply a role's preferred effort only when the route lists it.
           IF L-EFFORTLEN > 0 AND L-EFFORTLEN <= 64
              PERFORM VARYING CF-J FROM 1 BY 1
                 UNTIL CF-J > CF-R-EFFORTS-COUNT OR CF-FAIL = 1
                 IF CF-R-EF-LEN(CF-J) = L-EFFORTLEN AND
                    CF-R-EF-TEXT(CF-J)(1:CF-R-EF-LEN(CF-J)) =
                    L-EFFORT(1:L-EFFORTLEN)
                    MOVE 1 TO CF-R-EFFORT-PRESENT
                    MOVE L-EFFORTLEN TO CF-R-EFFORTLEN
                    MOVE L-EFFORT(1:L-EFFORTLEN)
                      TO CF-R-EFFORT(1:L-EFFORTLEN)
                 END-IF
              END-PERFORM
           END-IF
           PERFORM CF-OUT-RESET
           PERFORM CF-BUILD-ROUTE-JSON
           IF CF-FAIL = 1
              MOVE CF-ERR TO L-ERR
              GOBACK
           END-IF
           IF CF-OUTLEN > L-CANONMAX
              MOVE SPACES TO L-ERR
              STRING "resource_limit: canonical route too large"
                INTO L-ERR
              END-STRING
              GOBACK
           END-IF
           MOVE CF-OUT(1:CF-OUTLEN) TO L-CANON(1:CF-OUTLEN)
           MOVE CF-OUTLEN TO L-CANONLEN
           GOBACK.

       ENTRY "CONFIG-STOP-VALIDATE" USING L-STOP-WARN L-STOP-WARNLEN
             L-STOP-USD L-STOP-USDLEN L-ERR.
           MOVE SPACES TO L-ERR
           MOVE 0 TO CF-FAIL
           MOVE L-STOP-WARN(1:L-STOP-WARNLEN)
             TO CF-USD-TEXT(1:L-STOP-WARNLEN)
           MOVE L-STOP-WARNLEN TO CF-USD-TEXTLEN
           PERFORM CF-USD-PARSE
           IF CF-USD-OK NOT = 1
              MOVE CF-USD-ERR TO L-ERR
              GOBACK
           END-IF
           MOVE CF-PICOS TO CF-WARN-PICOS
           MOVE L-STOP-USD(1:L-STOP-USDLEN)
             TO CF-USD-TEXT(1:L-STOP-USDLEN)
           MOVE L-STOP-USDLEN TO CF-USD-TEXTLEN
           PERFORM CF-USD-PARSE
           IF CF-USD-OK NOT = 1
              MOVE CF-USD-ERR TO L-ERR
              GOBACK
           END-IF
           MOVE CF-PICOS TO CF-STOPCFG-PICOS
           IF CF-STOPCFG-PICOS = 0 OR
              CF-WARN-PICOS > CF-STOPCFG-PICOS
              MOVE SPACES TO L-ERR
              STRING
                "stop.stop_usd must be positive" DELIMITED BY SIZE
                " and at least as high as stop." DELIMITED BY SIZE
                "warn_usd" DELIMITED BY SIZE
                INTO L-ERR
              END-STRING
           END-IF
           GOBACK.

       CF-DO-ROUTE-PARSE.
           MOVE 0 TO CF-FAIL
           MOVE SPACES TO CF-ERR
           PERFORM CF-RESET-ROUTE
           MOVE L-JSON(1:L-LEN) TO CF-JSON(1:L-LEN)
           MOVE L-LEN TO CF-JSONLEN
           CALL "JSON-PARSE" USING CF-JSON CF-JSONLEN CF-ROOT
             CF-JERR CF-JERRPOS
           IF CF-ROOT = 0
              MOVE SPACES TO CF-ERR
              STRING
                "invalid config schema: invalid JSON" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING CF-ROOT CF-TYPE
           IF CF-TYPE NOT = 1
              MOVE SPACES TO CF-ERR
              STRING
                "invalid config schema: expecte" DELIMITED BY SIZE
                "d an object" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE CF-ROOT TO CF-ROUTE-NODE
           PERFORM CF-PARSE-ROUTE
           IF CF-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM CF-VALIDATE-ROUTE
           IF CF-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM CF-OUT-RESET
           PERFORM CF-BUILD-ROUTE-JSON
           EXIT.

       CF-RESET-ROUTE.
           MOVE 0 TO CF-R-BASE-PRESENT CF-R-MODEL-PRESENT
           MOVE 0 TO CF-R-BILLING-PRESENT
           MOVE 0 TO CF-R-BASELEN CF-R-MODELLEN CF-R-BILLINGLEN
           MOVE 0 TO CF-R-CLAUDELEN CF-R-CLAUDE-PRESENT
           MOVE 0 TO CF-R-EXPMODELLEN CF-R-EXPMODEL-PRESENT
           MOVE 0 TO CF-R-PROVONLY-COUNT
           MOVE 0 TO CF-R-EXPPROVLEN CF-R-EXPPROV-PRESENT
           MOVE 0 TO CF-R-CREDLEN CF-R-CRED-PRESENT
           MOVE 0 TO CF-R-CREDITSLEN CF-R-CREDITS-PRESENT
           MOVE 0 TO CF-R-EFFORTLEN CF-R-EFFORT-PRESENT
           MOVE 0 TO CF-R-EFFORTS-COUNT
           MOVE 0 TO CF-R-TIERLEN CF-R-TIER-PRESENT
           MOVE 0 TO CF-R-MAXTOK CF-R-MAXTOK-PRESENT
           MOVE 0 TO CF-R-STREAM CF-R-DISCACHE CF-R-PROMPTCACHE
           MOVE 0 TO CF-R-REQUEST-NODE CF-R-REQUEST-PRESENT
           MOVE 0 TO CF-R-REQUEST-COUNT
           MOVE 90 TO CF-R-TIMEOUT
           MOVE 0 TO CF-R-CONTEXT CF-R-CONTEXT-PRESENT
           MOVE 0 TO CF-R-SHORTEN CF-R-SHORTEN-PRESENT
           MOVE 0 TO CF-R-GOODFORLEN CF-R-GOODFOR-PRESENT
           MOVE 0 TO CF-R-PRICE-NODE CF-R-PRICE-PRESENT
           MOVE 0 TO CF-PRICE-COND-COUNT
           MOVE 0 TO CF-PRICE-CACHED-PRESENT
           MOVE 0 TO CF-PRICE-CACHEWRITE-PRESENT
           MOVE 0 TO CF-PRICE-REQUSD-PRESENT
           MOVE 0 TO CF-PRICE-NOTEUSD-PRESENT
           MOVE SPACES TO CF-R-BASE CF-R-MODEL CF-R-BILLING
           MOVE SPACES TO CF-R-CLAUDE CF-R-EXPMODEL CF-R-EXPPROV
           MOVE SPACES TO CF-R-CRED CF-R-CREDITS CF-R-EFFORT
           MOVE SPACES TO CF-R-TIER CF-R-GOODFOR
           EXIT.

       CF-RESET-VIEW.
           MOVE 0 TO CF-VIEW-READ-COUNT CF-VIEW-WRITE-COUNT
           MOVE 60 TO CF-VIEW-TIMEOUT
           MOVE 16384 TO CF-VIEW-MAXOUT
           EXIT.

       CF-RESET-LIMITS.
           MOVE 20 TO CF-L-MAXREQ
           MOVE 40 TO CF-L-MAXTOOL
           MOVE 600 TO CF-L-MAXWALL
           MOVE 100 TO CF-L-MAXSUBREQ
           MOVE 40 TO CF-L-MAXSEARCH
           MOVE 8 TO CF-L-MAXCONC
           EXIT.

       CF-RESET-STOP.
           MOVE "1.00" TO CF-STOPCFG-WARN
           MOVE 4 TO CF-STOPCFG-WARNLEN
           MOVE "5.00" TO CF-STOPCFG-STOPUSD
           MOVE 4 TO CF-STOPCFG-STOPUSDUSDLEN
           EXIT.

       CF-PARSE-CONFIG-OBJECT.
           CALL "JSON-TYPE" USING CF-ROOT CF-TYPE
           IF CF-TYPE NOT = 1
              MOVE SPACES TO CF-ERR
              STRING
                "invalid config schema: expecte" DELIMITED BY SIZE
                "d an object" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-OBJECT-COUNT" USING CF-ROOT CF-TCNT
           PERFORM VARYING CF-TI FROM 1 BY 1 UNTIL CF-TI > CF-TCNT
              CALL "JSON-OBJECT-AT" USING CF-ROOT CF-TI CF-CHILD
              CALL "JSON-GET-KEY" USING CF-CHILD CF-KEY 256
                CF-KEYLEN CF-JERR
              EVALUATE TRUE
                 WHEN CF-KEYLEN = 5 AND CF-KEY(1:5) = "route"
                    CALL "JSON-TYPE" USING CF-CHILD CF-TYPE
                    IF CF-TYPE NOT = 1
                       MOVE SPACES TO CF-ERR
                       STRING
                         "invalid config schema: rout" DELIMITED BY SIZE
                         "e m" DELIMITED BY SIZE
                         "ust be an object" DELIMITED BY SIZE
                         INTO CF-ERR
                       END-STRING
                       MOVE 1 TO CF-FAIL
                       EXIT PERFORM
                    END-IF
                    MOVE CF-CHILD TO CF-ROUTE-NODE
                    MOVE 1 TO CF-ROUTE-PRESENT
                    PERFORM CF-PARSE-ROUTE
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                    PERFORM CF-VALIDATE-ROUTE
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                 WHEN CF-KEYLEN = 13 AND
                      CF-KEY(1:13) = "system_prompt"
                    CALL "JSON-TYPE" USING CF-CHILD CF-TYPE
                    IF CF-TYPE = 7
                       CONTINUE
                    ELSE
                       IF CF-TYPE NOT = 3
                          MOVE SPACES TO CF-ERR
                          STRING
                            "invalid config schema: s" DELIMITED BY SIZE
                            "ystem_" DELIMITED BY SIZE
                            "prompt must be a string" DELIMITED BY SIZE
                            INTO CF-ERR
                          END-STRING
                          MOVE 1 TO CF-FAIL
                          EXIT PERFORM
                       END-IF
                       CALL "JSON-GET-STRING" USING CF-CHILD CF-STR
                         1048576 CF-STRLEN CF-JERR
                       IF CF-JERR NOT = SPACES
                          MOVE SPACES TO CF-ERR
                          STRING
                            "invalid config schema: s" DELIMITED BY SIZE
                            "ystem_" DELIMITED BY SIZE
                            "prompt too long" DELIMITED BY SIZE
                            INTO CF-ERR
                          END-STRING
                          MOVE 1 TO CF-FAIL
                          EXIT PERFORM
                       END-IF
                       MOVE 1 TO CF-SYSTEM-PRESENT
                       MOVE CF-STR(1:CF-STRLEN)
                         TO CF-SYSTEM(1:CF-STRLEN)
                       MOVE CF-STRLEN TO CF-SYSTEMLEN
                    END-IF
                 WHEN CF-KEYLEN = 9 AND
                      CF-KEY(1:9) = "authority"
                    MOVE CF-CHILD TO CF-NODE
                    PERFORM CF-PARSE-AUTHORITY
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                 WHEN CF-KEYLEN = 4 AND CF-KEY(1:4) = "view"
                    MOVE CF-CHILD TO CF-NODE
                    PERFORM CF-PARSE-VIEW
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                 WHEN CF-KEYLEN = 6 AND CF-KEY(1:6) = "limits"
                    MOVE CF-CHILD TO CF-NODE
                    PERFORM CF-PARSE-LIMITS
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                 WHEN CF-KEYLEN = 4 AND CF-KEY(1:4) = "stop"
                    MOVE CF-CHILD TO CF-NODE
                    PERFORM CF-PARSE-STOP
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                 WHEN OTHER
                    MOVE SPACES TO CF-ERR
                    STRING "invalid config schema: unknown field `"
                      CF-KEY(1:CF-KEYLEN) "`" DELIMITED BY SIZE
                      INTO CF-ERR
                    END-STRING
                    MOVE 1 TO CF-FAIL
                    EXIT PERFORM
              END-EVALUATE
           END-PERFORM
           EXIT.

       CF-GET-OPT-STR-1M.
           MOVE CF-NODE TO CF-SAVE1
           MOVE CF-KEY2(1:CF-KEY2LEN) TO CF-KEY(1:CF-KEY2LEN)
           MOVE CF-KEY2LEN TO CF-KEYLEN
           CALL "JSON-FIND" USING CF-NODE CF-KEY CF-KEYLEN CF-CHILD
           MOVE 0 TO CF-PRESENT CF-STRLEN
           IF CF-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING CF-CHILD CF-TYPE
           IF CF-TYPE = 7
              EXIT PARAGRAPH
           END-IF
           IF CF-TYPE NOT = 3
              MOVE SPACES TO CF-ERR
              STRING "invalid config schema: " FUNCTION TRIM(CF-KEY2)
                " must be a string" DELIMITED BY SIZE INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-GET-STRING" USING CF-CHILD CF-STR 1048576
             CF-STRLEN CF-JERR
           IF CF-JERR NOT = SPACES
              MOVE SPACES TO CF-ERR
              STRING
                "invalid config schema: string " DELIMITED BY SIZE
                "too long" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO CF-PRESENT
           MOVE CF-SAVE1 TO CF-NODE
           EXIT.

       CF-GET-OPT-STR-4K.
           MOVE CF-NODE TO CF-SAVE1
           MOVE CF-KEY2(1:CF-KEY2LEN) TO CF-KEY(1:CF-KEY2LEN)
           MOVE CF-KEY2LEN TO CF-KEYLEN
           CALL "JSON-FIND" USING CF-NODE CF-KEY CF-KEYLEN CF-CHILD
           MOVE 0 TO CF-PRESENT CF-STRLEN
           IF CF-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING CF-CHILD CF-TYPE
           IF CF-TYPE = 7
              EXIT PARAGRAPH
           END-IF
           IF CF-TYPE NOT = 3
              MOVE SPACES TO CF-ERR
              STRING "invalid config schema: " FUNCTION TRIM(CF-KEY2)
                " must be a string" DELIMITED BY SIZE INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-GET-STRING" USING CF-CHILD CF-STR 1048576
             CF-STRLEN CF-JERR
           IF CF-JERR NOT = SPACES OR CF-STRLEN > 4096
              MOVE SPACES TO CF-ERR
              STRING
                "invalid config schema: string " DELIMITED BY SIZE
                "too long" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO CF-PRESENT
           MOVE CF-SAVE1 TO CF-NODE
           EXIT.

       CF-GET-BOOL-FIELD.
           MOVE CF-NODE TO CF-SAVE1
           MOVE CF-KEY2(1:CF-KEY2LEN) TO CF-KEY(1:CF-KEY2LEN)
           MOVE CF-KEY2LEN TO CF-KEYLEN
           CALL "JSON-FIND" USING CF-NODE CF-KEY CF-KEYLEN CF-CHILD
           MOVE 0 TO CF-PRESENT CF-VAL
           IF CF-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-GET-BOOL" USING CF-CHILD CF-VAL CF-OK
           IF CF-OK NOT = 1
              MOVE SPACES TO CF-ERR
              STRING "invalid config schema: " FUNCTION TRIM(CF-KEY2)
                " must be a boolean" DELIMITED BY SIZE INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO CF-PRESENT
           MOVE CF-SAVE1 TO CF-NODE
           EXIT.

       CF-GET-U64-FIELD.
           MOVE CF-NODE TO CF-SAVE1
           MOVE CF-KEY2(1:CF-KEY2LEN) TO CF-KEY(1:CF-KEY2LEN)
           MOVE CF-KEY2LEN TO CF-KEYLEN
           CALL "JSON-FIND" USING CF-NODE CF-KEY CF-KEYLEN CF-CHILD
           MOVE 0 TO CF-PRESENT CF-VAL
           IF CF-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING CF-CHILD CF-TYPE
           IF CF-TYPE = 7
              EXIT PARAGRAPH
           END-IF
           IF CF-TYPE NOT = 4
              MOVE SPACES TO CF-ERR
              STRING "invalid config schema: " FUNCTION TRIM(CF-KEY2)
                " must be a whole number" DELIMITED BY SIZE INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-GET-INT" USING CF-CHILD CF-VAL CF-OK
           IF CF-OK NOT = 1 OR CF-VAL < 0
              MOVE SPACES TO CF-ERR
              STRING "invalid config schema: " FUNCTION TRIM(CF-KEY2)
                " must be a whole number" DELIMITED BY SIZE INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO CF-PRESENT
           MOVE CF-SAVE1 TO CF-NODE
           EXIT.

       CF-PARSE-AUTHORITY.
           CALL "JSON-TYPE" USING CF-NODE CF-TYPE
           IF CF-TYPE = 7
              EXIT PARAGRAPH
           END-IF
           IF CF-TYPE NOT = 1
              MOVE SPACES TO CF-ERR
              STRING
                "invalid config schema: authori" DELIMITED BY SIZE
                "ty must be an object" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO CF-AUTH-PRESENT
           CALL "JSON-OBJECT-COUNT" USING CF-NODE CF-CNT
           PERFORM VARYING CF-I FROM 1 BY 1 UNTIL CF-I > CF-CNT
              CALL "JSON-OBJECT-AT" USING CF-NODE CF-I CF-CHILD
              CALL "JSON-GET-KEY" USING CF-CHILD CF-KEY 256
                CF-KEYLEN CF-JERR
              IF CF-KEYLEN NOT = 14 OR
                 CF-KEY(1:14) NOT = "allow_dispatch"
                 MOVE SPACES TO CF-ERR
                 STRING "invalid config schema: unknown field `"
                   CF-KEY(1:CF-KEYLEN) "`" DELIMITED BY SIZE
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
                 EXIT PERFORM
              END-IF
              CALL "JSON-GET-BOOL" USING CF-CHILD CF-VAL CF-OK
              IF CF-OK NOT = 1
                 MOVE SPACES TO CF-ERR
                 STRING
                   "invalid config schema: allow_d" DELIMITED BY SIZE
                   "ispatch must be a boolean" DELIMITED BY SIZE
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
                 EXIT PERFORM
              END-IF
              MOVE CF-VAL TO CF-AUTH-ALLOW
           END-PERFORM
           EXIT.

       CF-PARSE-VIEW.
           CALL "JSON-TYPE" USING CF-NODE CF-TYPE
           IF CF-TYPE = 7
              EXIT PARAGRAPH
           END-IF
           IF CF-TYPE NOT = 1
              MOVE SPACES TO CF-ERR
              STRING
                "invalid config schema: view mu" DELIMITED BY SIZE
                "st be an object" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO CF-VIEW-PRESENT
           CALL "JSON-OBJECT-COUNT" USING CF-NODE CF-VCNT
           PERFORM VARYING CF-VI FROM 1 BY 1 UNTIL CF-VI > CF-VCNT
              CALL "JSON-OBJECT-AT" USING CF-NODE CF-VI CF-CHILD
              CALL "JSON-GET-KEY" USING CF-CHILD CF-KEY 256
                CF-KEYLEN CF-JERR
              EVALUATE TRUE
                 WHEN CF-KEYLEN = 4 AND CF-KEY(1:4) = "read"
                    MOVE CF-CHILD TO CF-NODE2
                    PERFORM CF-PARSE-READS
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                 WHEN CF-KEYLEN = 5 AND CF-KEY(1:5) = "write"
                    MOVE CF-CHILD TO CF-NODE2
                    PERFORM CF-PARSE-WRITES
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                 WHEN CF-KEYLEN = 15 AND
                      CF-KEY(1:15) = "timeout_seconds"
                    CALL "JSON-TYPE" USING CF-CHILD CF-TYPE
                    IF CF-TYPE NOT = 4
                       MOVE SPACES TO CF-ERR
                       STRING
                         "invalid config schema: time" DELIMITED BY SIZE
                         "out" DELIMITED BY SIZE
                         "_seconds must be a whole nu" DELIMITED BY SIZE
                         "mbe" DELIMITED BY SIZE
                         "r" DELIMITED BY SIZE
                         INTO CF-ERR
                       END-STRING
                       MOVE 1 TO CF-FAIL
                       EXIT PERFORM
                    END-IF
                    CALL "JSON-GET-INT" USING CF-CHILD CF-VAL CF-OK
                    IF CF-OK NOT = 1 OR CF-VAL < 0
                       MOVE SPACES TO CF-ERR
                       STRING
                         "invalid config schema: time" DELIMITED BY SIZE
                         "out" DELIMITED BY SIZE
                         "_seconds must be a whole nu" DELIMITED BY SIZE
                         "mbe" DELIMITED BY SIZE
                         "r" DELIMITED BY SIZE
                         INTO CF-ERR
                       END-STRING
                       MOVE 1 TO CF-FAIL
                       EXIT PERFORM
                    END-IF
                    MOVE CF-VAL TO CF-VIEW-TIMEOUT
                 WHEN CF-KEYLEN = 16 AND
                      CF-KEY(1:16) = "max_output_bytes"
                    CALL "JSON-TYPE" USING CF-CHILD CF-TYPE
                    IF CF-TYPE NOT = 4
                       MOVE SPACES TO CF-ERR
                       STRING
                         "invalid config schema: max_" DELIMITED BY SIZE
                         "out" DELIMITED BY SIZE
                         "put_bytes must be a whole n" DELIMITED BY SIZE
                         "umb" DELIMITED BY SIZE
                         "er" DELIMITED BY SIZE
                         INTO CF-ERR
                       END-STRING
                       MOVE 1 TO CF-FAIL
                       EXIT PERFORM
                    END-IF
                    CALL "JSON-GET-INT" USING CF-CHILD CF-VAL CF-OK
                    IF CF-OK NOT = 1 OR CF-VAL < 0
                       MOVE SPACES TO CF-ERR
                       STRING
                         "invalid config schema: max_" DELIMITED BY SIZE
                         "out" DELIMITED BY SIZE
                         "put_bytes must be a whole n" DELIMITED BY SIZE
                         "umb" DELIMITED BY SIZE
                         "er" DELIMITED BY SIZE
                         INTO CF-ERR
                       END-STRING
                       MOVE 1 TO CF-FAIL
                       EXIT PERFORM
                    END-IF
                    MOVE CF-VAL TO CF-VIEW-MAXOUT
                 WHEN OTHER
                    MOVE SPACES TO CF-ERR
                    STRING "invalid config schema: unknown field `"
                      CF-KEY(1:CF-KEYLEN) "`" DELIMITED BY SIZE
                      INTO CF-ERR
                    END-STRING
                    MOVE 1 TO CF-FAIL
                    EXIT PERFORM
              END-EVALUATE
           END-PERFORM
           IF CF-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO CF-FAIL
           PERFORM CF-VALIDATE-VIEW-CFG
           IF CF-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO CF-FAIL
           EXIT.

       CF-PARSE-READS.
           CALL "JSON-TYPE" USING CF-NODE2 CF-TYPE
           IF CF-TYPE NOT = 2
              MOVE SPACES TO CF-ERR
              STRING
                "invalid config schema: view.re" DELIMITED BY SIZE
                "ad must be an array" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-ARRAY-COUNT" USING CF-NODE2 CF-CNT
           MOVE 0 TO CF-VIEW-READ-COUNT
           PERFORM VARYING CF-I FROM 1 BY 1 UNTIL CF-I > CF-CNT
              CALL "JSON-ARRAY-AT" USING CF-NODE2 CF-I CF-ITEM
              CALL "JSON-GET-STRING" USING CF-ITEM CF-STR 4096
                CF-STRLEN CF-JERR
              IF CF-JERR NOT = SPACES
                 MOVE SPACES TO CF-ERR
                 STRING
                   "invalid config schema: view.re" DELIMITED BY SIZE
                   "ad must contain strings" DELIMITED BY SIZE
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
                 EXIT PERFORM
              END-IF
              IF CF-VIEW-READ-COUNT >= 32
                 MOVE SPACES TO CF-ERR
                 STRING
                   "resource_limit: view.read exce" DELIMITED BY SIZE
                   "eds 32 directories" DELIMITED BY SIZE
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
                 EXIT PERFORM
              END-IF
              ADD 1 TO CF-VIEW-READ-COUNT
              MOVE CF-STR(1:CF-STRLEN) TO
                CF-VR-TEXT(CF-VIEW-READ-COUNT)(1:CF-STRLEN)
              MOVE CF-STRLEN TO CF-VR-LEN(CF-VIEW-READ-COUNT)
           END-PERFORM
           EXIT.

       CF-PARSE-WRITES.
           CALL "JSON-TYPE" USING CF-NODE2 CF-TYPE
           IF CF-TYPE NOT = 2
              MOVE SPACES TO CF-ERR
              STRING
                "invalid config schema: view.wr" DELIMITED BY SIZE
                "ite must be an array" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-ARRAY-COUNT" USING CF-NODE2 CF-CNT
           MOVE 0 TO CF-VIEW-WRITE-COUNT
           PERFORM VARYING CF-I FROM 1 BY 1 UNTIL CF-I > CF-CNT
              CALL "JSON-ARRAY-AT" USING CF-NODE2 CF-I CF-ITEM
              CALL "JSON-GET-STRING" USING CF-ITEM CF-STR 4096
                CF-STRLEN CF-JERR
              IF CF-JERR NOT = SPACES
                 MOVE SPACES TO CF-ERR
                 STRING
                   "invalid config schema: view.wr" DELIMITED BY SIZE
                   "ite must contain strings" DELIMITED BY SIZE
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
                 EXIT PERFORM
              END-IF
              IF CF-VIEW-WRITE-COUNT >= 32
                 MOVE SPACES TO CF-ERR
                 STRING
                   "resource_limit: view.write exc" DELIMITED BY SIZE
                   "eeds 32 directories" DELIMITED BY SIZE
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
                 EXIT PERFORM
              END-IF
              ADD 1 TO CF-VIEW-WRITE-COUNT
              MOVE CF-STR(1:CF-STRLEN) TO
                CF-VW-TEXT(CF-VIEW-WRITE-COUNT)(1:CF-STRLEN)
              MOVE CF-STRLEN TO CF-VW-LEN(CF-VIEW-WRITE-COUNT)
           END-PERFORM
           EXIT.

       CF-PARSE-LIMITS.
           CALL "JSON-TYPE" USING CF-NODE CF-TYPE
           IF CF-TYPE = 7
              EXIT PARAGRAPH
           END-IF
           IF CF-TYPE NOT = 1
              MOVE SPACES TO CF-ERR
              STRING
                "invalid config schema: limits " DELIMITED BY SIZE
                "must be an object" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO CF-LIMITS-PRESENT
           CALL "JSON-OBJECT-COUNT" USING CF-NODE CF-CNT
           PERFORM VARYING CF-I FROM 1 BY 1 UNTIL CF-I > CF-CNT
              CALL "JSON-OBJECT-AT" USING CF-NODE CF-I CF-CHILD
              CALL "JSON-GET-KEY" USING CF-CHILD CF-KEY 256
                CF-KEYLEN CF-JERR
              IF CF-KEYLEN = 19 AND
                 CF-KEY(1:19) = "max_helper_requests"
                 MOVE SPACES TO CF-ERR
                 STRING
                   "invalid_settings_file: line 1:" DELIMITED BY SIZE
                   " ""max_helper_requests"" is no" DELIMITED BY SIZE
                   "w called ""max_subagent_reques" DELIMITED BY SIZE
                   "ts""; rename it in this file" DELIMITED BY SIZE
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
                 EXIT PERFORM
              END-IF
              MOVE CF-CHILD TO CF-NODE2
              MOVE CF-KEY(1:CF-KEYLEN) TO CF-KEY2(1:CF-KEYLEN)
              MOVE CF-KEYLEN TO CF-KEY2LEN
              MOVE CF-NODE TO CF-SAVE2
              MOVE CF-CHILD TO CF-CHILD
              CALL "JSON-TYPE" USING CF-NODE2 CF-TYPE
              IF CF-TYPE NOT = 4
                 MOVE SPACES TO CF-ERR
                 STRING "invalid config schema: limits."
                   CF-KEY(1:CF-KEYLEN) " must be a whole number"
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
                 EXIT PERFORM
              END-IF
              CALL "JSON-GET-INT" USING CF-NODE2 CF-VAL CF-OK
              IF CF-OK NOT = 1 OR CF-VAL < 0
                 MOVE SPACES TO CF-ERR
                 STRING "invalid config schema: limits."
                   CF-KEY(1:CF-KEYLEN) " must be a whole number"
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
                 EXIT PERFORM
              END-IF
              EVALUATE TRUE
                 WHEN CF-KEYLEN = 12 AND
                      CF-KEY(1:12) = "max_requests"
                    MOVE CF-VAL TO CF-L-MAXREQ
                 WHEN CF-KEYLEN = 14 AND
                      CF-KEY(1:14) = "max_tool_calls"
                    MOVE CF-VAL TO CF-L-MAXTOOL
                 WHEN CF-KEYLEN = 16 AND
                      CF-KEY(1:16) = "max_wall_seconds"
                    MOVE CF-VAL TO CF-L-MAXWALL
                 WHEN CF-KEYLEN = 21 AND
                      CF-KEY(1:21) = "max_subagent_requests"
                    MOVE CF-VAL TO CF-L-MAXSUBREQ
                 WHEN CF-KEYLEN = 12 AND
                      CF-KEY(1:12) = "max_searches"
                    MOVE CF-VAL TO CF-L-MAXSEARCH
                 WHEN CF-KEYLEN = 24 AND
                      CF-KEY(1:24) = "max_subagent_concurrency"
                    MOVE CF-VAL TO CF-L-MAXCONC
                 WHEN OTHER
                    MOVE SPACES TO CF-ERR
                    STRING "invalid config schema: unknown field `"
                      CF-KEY(1:CF-KEYLEN) "`" DELIMITED BY SIZE
                      INTO CF-ERR
                    END-STRING
                    MOVE 1 TO CF-FAIL
                    EXIT PERFORM
              END-EVALUATE
           END-PERFORM
           IF CF-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM CF-VALIDATE-LIMITS-CFG
           EXIT.

       CF-PARSE-STOP.
           CALL "JSON-TYPE" USING CF-NODE CF-TYPE
           IF CF-TYPE = 7
              EXIT PARAGRAPH
           END-IF
           IF CF-TYPE NOT = 1
              MOVE SPACES TO CF-ERR
              STRING
                "invalid config schema: stop mu" DELIMITED BY SIZE
                "st be an object" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO CF-STOPCFG-PRESENT
           CALL "JSON-OBJECT-COUNT" USING CF-NODE CF-CNT
           PERFORM VARYING CF-I FROM 1 BY 1 UNTIL CF-I > CF-CNT
              CALL "JSON-OBJECT-AT" USING CF-NODE CF-I CF-CHILD
              CALL "JSON-GET-KEY" USING CF-CHILD CF-KEY 256
                CF-KEYLEN CF-JERR
              CALL "JSON-TYPE" USING CF-CHILD CF-TYPE
              IF CF-TYPE NOT = 3
                 MOVE SPACES TO CF-ERR
                 STRING "invalid config schema: stop."
                   CF-KEY(1:CF-KEYLEN) " must be a string"
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
                 EXIT PERFORM
              END-IF
              CALL "JSON-GET-STRING" USING CF-CHILD CF-STR 64
                CF-STRLEN CF-JERR
              IF CF-JERR NOT = SPACES
                 MOVE SPACES TO CF-ERR
                 STRING
                   "invalid config schema: stop st" DELIMITED BY SIZE
                   "ring too long" DELIMITED BY SIZE
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
                 EXIT PERFORM
              END-IF
              EVALUATE TRUE
                 WHEN CF-KEYLEN = 8 AND CF-KEY(1:8) = "warn_usd"
                    MOVE CF-STR(1:CF-STRLEN)
                      TO CF-STOPCFG-WARN(1:CF-STRLEN)
                    MOVE CF-STRLEN TO CF-STOPCFG-WARNLEN
                 WHEN CF-KEYLEN = 8 AND CF-KEY(1:8) = "stop_usd"
                    MOVE CF-STR(1:CF-STRLEN)
                      TO CF-STOPCFG-STOPUSD(1:CF-STRLEN)
                    MOVE CF-STRLEN TO CF-STOPCFG-STOPUSDUSDLEN
                 WHEN OTHER
                    MOVE SPACES TO CF-ERR
                    STRING "invalid config schema: unknown field `"
                      CF-KEY(1:CF-KEYLEN) "`" DELIMITED BY SIZE
                      INTO CF-ERR
                    END-STRING
                    MOVE 1 TO CF-FAIL
                    EXIT PERFORM
              END-EVALUATE
           END-PERFORM
           EXIT.

       CF-OPT-STRING-CHILD.
           MOVE 0 TO CF-PRESENT CF-STRLEN
           CALL "JSON-TYPE" USING CF-CHILD CF-TYPE
           IF CF-TYPE = 7
              EXIT PARAGRAPH
           END-IF
           IF CF-TYPE NOT = 3
              MOVE SPACES TO CF-ERR
              STRING "invalid config schema: " CF-KEY(1:CF-KEYLEN)
                " must be a string" DELIMITED BY SIZE INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-GET-STRING" USING CF-CHILD CF-STR 1048576
             CF-STRLEN CF-JERR
           IF CF-JERR NOT = SPACES
              MOVE SPACES TO CF-ERR
              STRING
                "invalid config schema: string " DELIMITED BY SIZE
                "too long" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO CF-PRESENT
           EXIT.

       CF-REQ-STRING-CHILD.
           MOVE 0 TO CF-STRLEN
           CALL "JSON-TYPE" USING CF-CHILD CF-TYPE
           IF CF-TYPE NOT = 3
              MOVE SPACES TO CF-ERR
              STRING "invalid config schema: " CF-KEY(1:CF-KEYLEN)
                " must be a string" DELIMITED BY SIZE INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-GET-STRING" USING CF-CHILD CF-STR 1048576
             CF-STRLEN CF-JERR
           IF CF-JERR NOT = SPACES
              MOVE SPACES TO CF-ERR
              STRING
                "invalid config schema: string " DELIMITED BY SIZE
                "too long" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
           END-IF
           EXIT.

       CF-U64-CHILD.
           MOVE 0 TO CF-PRESENT CF-VAL
           CALL "JSON-TYPE" USING CF-CHILD CF-TYPE
           IF CF-TYPE = 7
              EXIT PARAGRAPH
           END-IF
           IF CF-TYPE NOT = 4
              MOVE SPACES TO CF-ERR
              STRING "invalid config schema: " CF-KEY(1:CF-KEYLEN)
                " must be a whole number" DELIMITED BY SIZE INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-GET-INT" USING CF-CHILD CF-VAL CF-OK
           IF CF-OK NOT = 1 OR CF-VAL < 0
              MOVE SPACES TO CF-ERR
              STRING "invalid config schema: " CF-KEY(1:CF-KEYLEN)
                " must be a whole number" DELIMITED BY SIZE INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO CF-PRESENT
           EXIT.

       CF-BOOL-CHILD.
           MOVE 0 TO CF-PRESENT CF-VAL
           CALL "JSON-GET-BOOL" USING CF-CHILD CF-VAL CF-OK
           IF CF-OK NOT = 1
              MOVE SPACES TO CF-ERR
              STRING "invalid config schema: " CF-KEY(1:CF-KEYLEN)
                " must be a boolean" DELIMITED BY SIZE INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO CF-PRESENT
           EXIT.

       CF-PARSE-ROUTE.
           CALL "JSON-OBJECT-COUNT" USING CF-ROUTE-NODE CF-RCNT
           PERFORM VARYING CF-RI FROM 1 BY 1 UNTIL CF-RI > CF-RCNT
              CALL "JSON-OBJECT-AT" USING CF-ROUTE-NODE CF-RI CF-CHILD
              CALL "JSON-GET-KEY" USING CF-CHILD CF-KEY 256
                CF-KEYLEN CF-JERR
              EVALUATE TRUE
                 WHEN CF-KEYLEN = 8 AND CF-KEY(1:8) = "base_url"
                    PERFORM CF-REQ-STRING-CHILD
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                    IF CF-STRLEN > 4096
                       MOVE SPACES TO CF-ERR
                       STRING
                         "invalid config schema: base" DELIMITED BY SIZE
                         "_ur" DELIMITED BY SIZE
                         "l too long" DELIMITED BY SIZE
                         INTO CF-ERR
                       END-STRING
                       MOVE 1 TO CF-FAIL
                       EXIT PERFORM
                    END-IF
                    MOVE 1 TO CF-R-BASE-PRESENT
                    MOVE CF-STR(1:CF-STRLEN)
                      TO CF-R-BASE(1:CF-STRLEN)
                    MOVE CF-STRLEN TO CF-R-BASELEN
                 WHEN CF-KEYLEN = 5 AND CF-KEY(1:5) = "model"
                    PERFORM CF-REQ-STRING-CHILD
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                    IF CF-STRLEN > 512
                       MOVE SPACES TO CF-ERR
                       STRING
                         "invalid config schema: mode" DELIMITED BY SIZE
                         "l t" DELIMITED BY SIZE
                         "oo long" DELIMITED BY SIZE
                         INTO CF-ERR
                       END-STRING
                       MOVE 1 TO CF-FAIL
                       EXIT PERFORM
                    END-IF
                    MOVE 1 TO CF-R-MODEL-PRESENT
                    MOVE CF-STR(1:CF-STRLEN)
                      TO CF-R-MODEL(1:CF-STRLEN)
                    MOVE CF-STRLEN TO CF-R-MODELLEN
                 WHEN CF-KEYLEN = 7 AND CF-KEY(1:7) = "billing"
                    PERFORM CF-REQ-STRING-CHILD
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                    IF CF-STRLEN > 16
                       MOVE SPACES TO CF-ERR
                       STRING
                         "invalid config schema: bill" DELIMITED BY SIZE
                         "ing" DELIMITED BY SIZE
                         " too long" DELIMITED BY SIZE
                         INTO CF-ERR
                       END-STRING
                       MOVE 1 TO CF-FAIL
                       EXIT PERFORM
                    END-IF
                    MOVE 1 TO CF-R-BILLING-PRESENT
                    MOVE CF-STR(1:CF-STRLEN)
                      TO CF-R-BILLING(1:CF-STRLEN)
                    MOVE CF-STRLEN TO CF-R-BILLINGLEN
                 WHEN CF-KEYLEN = 11 AND
                      CF-KEY(1:11) = "claude_code"
                    PERFORM CF-OPT-STRING-CHILD
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                    IF CF-PRESENT = 1
                       IF CF-STRLEN > 4096
                          MOVE SPACES TO CF-ERR
                          STRING
                            "invalid config schema: c" DELIMITED BY SIZE
                            "laude_" DELIMITED BY SIZE
                            "code too long" DELIMITED BY SIZE
                            INTO CF-ERR
                          END-STRING
                          MOVE 1 TO CF-FAIL
                          EXIT PERFORM
                       END-IF
                       MOVE 1 TO CF-R-CLAUDE-PRESENT
                       MOVE CF-STR(1:CF-STRLEN)
                         TO CF-R-CLAUDE(1:CF-STRLEN)
                       MOVE CF-STRLEN TO CF-R-CLAUDELEN
                    END-IF
                 WHEN CF-KEYLEN = 23 AND
                      CF-KEY(1:23) = "expected_response_model"
                    PERFORM CF-OPT-STRING-CHILD
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                    IF CF-PRESENT = 1
                       IF CF-STRLEN > 512
                          MOVE SPACES TO CF-ERR
                          STRING
                            "invalid config schema: e" DELIMITED BY SIZE
                            "xpecte" DELIMITED BY SIZE
                            "d_response_model too lon" DELIMITED BY SIZE
                            "g" DELIMITED BY SIZE
                            INTO CF-ERR
                          END-STRING
                          MOVE 1 TO CF-FAIL
                          EXIT PERFORM
                       END-IF
                       MOVE 1 TO CF-R-EXPMODEL-PRESENT
                       MOVE CF-STR(1:CF-STRLEN)
                         TO CF-R-EXPMODEL(1:CF-STRLEN)
                       MOVE CF-STRLEN TO CF-R-EXPMODELLEN
                    END-IF
                 WHEN CF-KEYLEN = 13 AND
                      CF-KEY(1:13) = "provider_only"
                    PERFORM CF-PARSE-PROVIDER-ONLY
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                 WHEN CF-KEYLEN = 26 AND
                      CF-KEY(1:26) = "expected_response_provider"
                    PERFORM CF-OPT-STRING-CHILD
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                    IF CF-PRESENT = 1
                       IF CF-STRLEN > 256
                          MOVE SPACES TO CF-ERR
                          STRING
                            "invalid config schema: e" DELIMITED BY SIZE
                            "xpecte" DELIMITED BY SIZE
                            "d_response_provider too " DELIMITED BY SIZE
                            "long" DELIMITED BY SIZE
                            INTO CF-ERR
                          END-STRING
                          MOVE 1 TO CF-FAIL
                          EXIT PERFORM
                       END-IF
                       MOVE 1 TO CF-R-EXPPROV-PRESENT
                       MOVE CF-STR(1:CF-STRLEN)
                         TO CF-R-EXPPROV(1:CF-STRLEN)
                       MOVE CF-STRLEN TO CF-R-EXPPROVLEN
                    END-IF
                 WHEN CF-KEYLEN = 15 AND
                      CF-KEY(1:15) = "credential_file"
                    PERFORM CF-OPT-STRING-CHILD
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                    IF CF-PRESENT = 1
                       IF CF-STRLEN > 4096
                          MOVE SPACES TO CF-ERR
                          STRING
                            "invalid config schema: c" DELIMITED BY SIZE
                            "redent" DELIMITED BY SIZE
                            "ial_file too long" DELIMITED BY SIZE
                            INTO CF-ERR
                          END-STRING
                          MOVE 1 TO CF-FAIL
                          EXIT PERFORM
                       END-IF
                       MOVE 1 TO CF-R-CRED-PRESENT
                       MOVE CF-STR(1:CF-STRLEN)
                         TO CF-R-CRED(1:CF-STRLEN)
                       MOVE CF-STRLEN TO CF-R-CREDLEN
                    END-IF
                 WHEN CF-KEYLEN = 18 AND
                      CF-KEY(1:18) = "credits_blocked_on"
                    PERFORM CF-OPT-STRING-CHILD
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                    IF CF-PRESENT = 1
                       IF CF-STRLEN > 64
                          MOVE SPACES TO CF-ERR
                          STRING
                            "invalid config schema: c" DELIMITED BY SIZE
                            "redits" DELIMITED BY SIZE
                            "_blocked_on too long" DELIMITED BY SIZE
                            INTO CF-ERR
                          END-STRING
                          MOVE 1 TO CF-FAIL
                          EXIT PERFORM
                       END-IF
                       MOVE 1 TO CF-R-CREDITS-PRESENT
                       MOVE CF-STR(1:CF-STRLEN)
                         TO CF-R-CREDITS(1:CF-STRLEN)
                       MOVE CF-STRLEN TO CF-R-CREDITSLEN
                    END-IF
                 WHEN CF-KEYLEN = 16 AND
                      CF-KEY(1:16) = "reasoning_effort"
                    PERFORM CF-OPT-STRING-CHILD
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                    IF CF-PRESENT = 1
                       IF CF-STRLEN > 64
                          MOVE SPACES TO CF-ERR
                          STRING
                            "invalid config schema: r" DELIMITED BY SIZE
                            "easoni" DELIMITED BY SIZE
                            "ng_effort too long" DELIMITED BY SIZE
                            INTO CF-ERR
                          END-STRING
                          MOVE 1 TO CF-FAIL
                          EXIT PERFORM
                       END-IF
                       MOVE 1 TO CF-R-EFFORT-PRESENT
                       MOVE CF-STR(1:CF-STRLEN)
                         TO CF-R-EFFORT(1:CF-STRLEN)
                       MOVE CF-STRLEN TO CF-R-EFFORTLEN
                    END-IF
                 WHEN CF-KEYLEN = 7 AND CF-KEY(1:7) = "efforts"
                    PERFORM CF-PARSE-EFFORTS
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                 WHEN CF-KEYLEN = 12 AND
                      CF-KEY(1:12) = "service_tier"
                    PERFORM CF-OPT-STRING-CHILD
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                    IF CF-PRESENT = 1
                       IF CF-STRLEN > 32
                          MOVE SPACES TO CF-ERR
                          STRING
                            "invalid config schema: s" DELIMITED BY SIZE
                            "ervice" DELIMITED BY SIZE
                            "_tier too long" DELIMITED BY SIZE
                            INTO CF-ERR
                          END-STRING
                          MOVE 1 TO CF-FAIL
                          EXIT PERFORM
                       END-IF
                       MOVE 1 TO CF-R-TIER-PRESENT
                       MOVE CF-STR(1:CF-STRLEN)
                         TO CF-R-TIER(1:CF-STRLEN)
                       MOVE CF-STRLEN TO CF-R-TIERLEN
                    END-IF
                 WHEN CF-KEYLEN = 10 AND CF-KEY(1:10) = "max_tokens"
                    PERFORM CF-U64-CHILD
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                    IF CF-PRESENT = 1
                       MOVE 1 TO CF-R-MAXTOK-PRESENT
                       MOVE CF-VAL TO CF-R-MAXTOK
                    END-IF
                 WHEN CF-KEYLEN = 6 AND CF-KEY(1:6) = "stream"
                    PERFORM CF-BOOL-CHILD
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                    MOVE CF-VAL TO CF-R-STREAM
                 WHEN CF-KEYLEN = 22 AND
                      CF-KEY(1:22) = "disable_provider_cache"
                    PERFORM CF-BOOL-CHILD
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                    MOVE CF-VAL TO CF-R-DISCACHE
                 WHEN CF-KEYLEN = 12 AND
                      CF-KEY(1:12) = "prompt_cache"
                    PERFORM CF-BOOL-CHILD
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                    MOVE CF-VAL TO CF-R-PROMPTCACHE
                 WHEN CF-KEYLEN = 7 AND CF-KEY(1:7) = "request"
                    CALL "JSON-TYPE" USING CF-CHILD CF-TYPE
                    IF CF-TYPE NOT = 1
                       MOVE SPACES TO CF-ERR
                       STRING
                         "invalid config schema: requ" DELIMITED BY SIZE
                         "est" DELIMITED BY SIZE
                         " must be an object" DELIMITED BY SIZE
                         INTO CF-ERR
                       END-STRING
                       MOVE 1 TO CF-FAIL
                       EXIT PERFORM
                    END-IF
                    MOVE CF-CHILD TO CF-R-REQUEST-NODE
                    MOVE 1 TO CF-R-REQUEST-PRESENT
                    CALL "JSON-OBJECT-COUNT" USING CF-CHILD
                      CF-R-REQUEST-COUNT
                 WHEN CF-KEYLEN = 15 AND
                      CF-KEY(1:15) = "timeout_seconds"
                    CALL "JSON-TYPE" USING CF-CHILD CF-TYPE
                    IF CF-TYPE NOT = 4
                       MOVE SPACES TO CF-ERR
                       STRING
                         "invalid config schema: time" DELIMITED BY SIZE
                         "out" DELIMITED BY SIZE
                         "_seconds must be a whole nu" DELIMITED BY SIZE
                         "mbe" DELIMITED BY SIZE
                         "r" DELIMITED BY SIZE
                         INTO CF-ERR
                       END-STRING
                       MOVE 1 TO CF-FAIL
                       EXIT PERFORM
                    END-IF
                    CALL "JSON-GET-INT" USING CF-CHILD CF-VAL CF-OK
                    IF CF-OK NOT = 1 OR CF-VAL < 0
                       MOVE SPACES TO CF-ERR
                       STRING
                         "invalid config schema: time" DELIMITED BY SIZE
                         "out" DELIMITED BY SIZE
                         "_seconds must be a whole nu" DELIMITED BY SIZE
                         "mbe" DELIMITED BY SIZE
                         "r" DELIMITED BY SIZE
                         INTO CF-ERR
                       END-STRING
                       MOVE 1 TO CF-FAIL
                       EXIT PERFORM
                    END-IF
                    MOVE CF-VAL TO CF-R-TIMEOUT
                 WHEN CF-KEYLEN = 14 AND
                      CF-KEY(1:14) = "context_tokens"
                    PERFORM CF-U64-CHILD
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                    IF CF-PRESENT = 1
                       MOVE 1 TO CF-R-CONTEXT-PRESENT
                       MOVE CF-VAL TO CF-R-CONTEXT
                    END-IF
                 WHEN CF-KEYLEN = 10 AND CF-KEY(1:10) = "shorten_at"
                    PERFORM CF-U64-CHILD
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                    IF CF-PRESENT = 1
                       MOVE 1 TO CF-R-SHORTEN-PRESENT
                       MOVE CF-VAL TO CF-R-SHORTEN
                    END-IF
                 WHEN CF-KEYLEN = 8 AND CF-KEY(1:8) = "good_for"
                    PERFORM CF-OPT-STRING-CHILD
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                    IF CF-PRESENT = 1
                       IF CF-STRLEN > 1024
                          MOVE SPACES TO CF-ERR
                          STRING
                            "invalid config schema: g" DELIMITED BY SIZE
                            "ood_fo" DELIMITED BY SIZE
                            "r too long" DELIMITED BY SIZE
                            INTO CF-ERR
                          END-STRING
                          MOVE 1 TO CF-FAIL
                          EXIT PERFORM
                       END-IF
                       MOVE 1 TO CF-R-GOODFOR-PRESENT
                       MOVE CF-STR(1:CF-STRLEN)
                         TO CF-R-GOODFOR(1:CF-STRLEN)
                       MOVE CF-STRLEN TO CF-R-GOODFORLEN
                    END-IF
                 WHEN CF-KEYLEN = 5 AND CF-KEY(1:5) = "price"
                    MOVE CF-CHILD TO CF-NODE2
                    PERFORM CF-PARSE-PRICE
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                 WHEN OTHER
                    MOVE SPACES TO CF-ERR
                    STRING "invalid config schema: unknown field `"
                      CF-KEY(1:CF-KEYLEN) "`" DELIMITED BY SIZE
                      INTO CF-ERR
                    END-STRING
                    MOVE 1 TO CF-FAIL
                    EXIT PERFORM
              END-EVALUATE
           END-PERFORM
           IF CF-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF CF-R-BASE-PRESENT NOT = 1
              MOVE SPACES TO CF-ERR
              STRING
                "invalid config schema: missing" DELIMITED BY SIZE
                " field `base_url`" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           IF CF-R-MODEL-PRESENT NOT = 1
              MOVE SPACES TO CF-ERR
              STRING
                "invalid config schema: missing" DELIMITED BY SIZE
                " field `model`" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           IF CF-R-BILLING-PRESENT NOT = 1
              MOVE SPACES TO CF-ERR
              STRING
                "invalid config schema: missing" DELIMITED BY SIZE
                " field `billing`" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           EXIT.

       CF-PARSE-PROVIDER-ONLY.
           CALL "JSON-TYPE" USING CF-CHILD CF-TYPE
           IF CF-TYPE NOT = 2
              MOVE SPACES TO CF-ERR
              STRING
                "invalid config schema: provide" DELIMITED BY SIZE
                "r_only must be an array" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-ARRAY-COUNT" USING CF-CHILD CF-CNT
           MOVE 0 TO CF-R-PROVONLY-COUNT
           PERFORM VARYING CF-J FROM 1 BY 1 UNTIL CF-J > CF-CNT
              CALL "JSON-ARRAY-AT" USING CF-CHILD CF-J CF-ITEM
              CALL "JSON-GET-STRING" USING CF-ITEM CF-STR 256
                CF-STRLEN CF-JERR
              IF CF-JERR NOT = SPACES
                 MOVE SPACES TO CF-ERR
                 STRING
                   "invalid config schema: provide" DELIMITED BY SIZE
                   "r_only must contain strings" DELIMITED BY SIZE
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
                 EXIT PERFORM
              END-IF
              IF CF-R-PROVONLY-COUNT >= 64
                 MOVE SPACES TO CF-ERR
                 STRING
                   "resource_limit: provider_only " DELIMITED BY SIZE
                   "exceeds 64 entries" DELIMITED BY SIZE
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
                 EXIT PERFORM
              END-IF
              ADD 1 TO CF-R-PROVONLY-COUNT
              MOVE CF-STR(1:CF-STRLEN) TO
                CF-R-PO-TEXT(CF-R-PROVONLY-COUNT)(1:CF-STRLEN)
              MOVE CF-STRLEN TO CF-R-PO-LEN(CF-R-PROVONLY-COUNT)
           END-PERFORM
           EXIT.

       CF-PARSE-EFFORTS.
           CALL "JSON-TYPE" USING CF-CHILD CF-TYPE
           IF CF-TYPE NOT = 2
              MOVE SPACES TO CF-ERR
              STRING
                "invalid config schema: efforts" DELIMITED BY SIZE
                " must be an array" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-ARRAY-COUNT" USING CF-CHILD CF-CNT
           MOVE 0 TO CF-R-EFFORTS-COUNT
           PERFORM VARYING CF-J FROM 1 BY 1 UNTIL CF-J > CF-CNT
              CALL "JSON-ARRAY-AT" USING CF-CHILD CF-J CF-ITEM
              CALL "JSON-GET-STRING" USING CF-ITEM CF-STR 64
                CF-STRLEN CF-JERR
              IF CF-JERR NOT = SPACES
                 MOVE SPACES TO CF-ERR
                 STRING
                   "invalid config schema: efforts" DELIMITED BY SIZE
                   " must contain strings" DELIMITED BY SIZE
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
                 EXIT PERFORM
              END-IF
              IF CF-R-EFFORTS-COUNT >= 64
                 MOVE SPACES TO CF-ERR
                 STRING
                   "resource_limit: efforts exceed" DELIMITED BY SIZE
                   "s 64 entries" DELIMITED BY SIZE
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
                 EXIT PERFORM
              END-IF
              ADD 1 TO CF-R-EFFORTS-COUNT
              MOVE CF-STR(1:CF-STRLEN) TO
                CF-R-EF-TEXT(CF-R-EFFORTS-COUNT)(1:CF-STRLEN)
              MOVE CF-STRLEN TO CF-R-EF-LEN(CF-R-EFFORTS-COUNT)
           END-PERFORM
           EXIT.

       CF-PARSE-PRICE.
           MOVE 0 TO CF-R-PRICE-PRESENT CF-PRICE-CACHED-PRESENT
           MOVE 0 TO CF-PRICE-CACHEWRITE-PRESENT
           MOVE 0 TO CF-PRICE-REQUSD-PRESENT CF-PRICE-NOTEUSD-PRESENT
           MOVE 0 TO CF-PRICE-COND-PRESENT CF-PRICE-COND-COUNT
           MOVE SPACES TO CF-PRICE-INUSD CF-PRICE-CACHED
           MOVE SPACES TO CF-PRICE-CACHEWRITE CF-PRICE-OUTUSD
           MOVE SPACES TO CF-PRICE-REQUSD CF-PRICE-NOTEUSD
           MOVE SPACES TO CF-PRICE-CHECKED
           MOVE 0 TO CF-PRICE-INUSDLEN CF-PRICE-CACHEDLEN
           MOVE 0 TO CF-PRICE-CACHEWRITELEN CF-PRICE-OUTUSDLEN
           MOVE 0 TO CF-PRICE-REQUSDLEN CF-PRICE-NOTEUSDUSDLEN
           MOVE 0 TO CF-PRICE-CHECKEDLEN
           CALL "JSON-TYPE" USING CF-NODE2 CF-TYPE
           IF CF-TYPE = 7
              EXIT PARAGRAPH
           END-IF
           IF CF-TYPE NOT = 1
              MOVE SPACES TO CF-ERR
              STRING
                "invalid config schema: price m" DELIMITED BY SIZE
                "ust be an object" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO CF-R-PRICE-PRESENT
           MOVE CF-NODE2 TO CF-R-PRICE-NODE
           CALL "JSON-OBJECT-COUNT" USING CF-NODE2 CF-PCNT
           PERFORM VARYING CF-PI FROM 1 BY 1 UNTIL CF-PI > CF-PCNT
              CALL "JSON-OBJECT-AT" USING CF-NODE2 CF-PI CF-CHILD
              CALL "JSON-GET-KEY" USING CF-CHILD CF-KEY 256
                CF-KEYLEN CF-JERR
              EVALUATE TRUE
                 WHEN CF-KEYLEN = 9 AND CF-KEY(1:9) = "input_usd"
                    PERFORM CF-PRICE-REQUSD-STR
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                    MOVE CF-STR(1:CF-STRLEN)
                      TO CF-PRICE-INUSD(1:CF-STRLEN)
                    MOVE CF-STRLEN TO CF-PRICE-INUSDLEN
                 WHEN CF-KEYLEN = 16 AND
                      CF-KEY(1:16) = "cached_input_usd"
                    PERFORM CF-PRICE-OPT-STR
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                    IF CF-PRESENT = 1
                       MOVE 1 TO CF-PRICE-CACHED-PRESENT
                       MOVE CF-STR(1:CF-STRLEN)
                         TO CF-PRICE-CACHED(1:CF-STRLEN)
                       MOVE CF-STRLEN TO CF-PRICE-CACHEDLEN
                    END-IF
                 WHEN CF-KEYLEN = 15 AND
                      CF-KEY(1:15) = "cache_write_usd"
                    PERFORM CF-PRICE-OPT-STR
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                    IF CF-PRESENT = 1
                       MOVE 1 TO CF-PRICE-CACHEWRITE-PRESENT
                       MOVE CF-STR(1:CF-STRLEN)
                         TO CF-PRICE-CACHEWRITE(1:CF-STRLEN)
                       MOVE CF-STRLEN TO CF-PRICE-CACHEWRITELEN
                    END-IF
                 WHEN CF-KEYLEN = 10 AND CF-KEY(1:10) = "output_usd"
                    PERFORM CF-PRICE-REQUSD-STR
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                    MOVE CF-STR(1:CF-STRLEN)
                      TO CF-PRICE-OUTUSD(1:CF-STRLEN)
                    MOVE CF-STRLEN TO CF-PRICE-OUTUSDLEN
                 WHEN CF-KEYLEN = 11 AND
                      CF-KEY(1:11) = "request_usd"
                    PERFORM CF-PRICE-OPT-STR
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                    IF CF-PRESENT = 1
                       MOVE 1 TO CF-PRICE-REQUSD-PRESENT
                       MOVE CF-STR(1:CF-STRLEN)
                         TO CF-PRICE-REQUSD(1:CF-STRLEN)
                       MOVE CF-STRLEN TO CF-PRICE-REQUSDLEN
                    END-IF
                 WHEN CF-KEYLEN = 11 AND CF-KEY(1:11) = "conditional"
                    MOVE CF-CHILD TO CF-PRICE-COND-NODE
                    PERFORM CF-PARSE-CONDITIONAL
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                 WHEN CF-KEYLEN = 4 AND CF-KEY(1:4) = "also"
                    PERFORM CF-PRICE-OPT-STR
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                    IF CF-PRESENT = 1
                       MOVE 1 TO CF-PRICE-NOTEUSD-PRESENT
                       MOVE CF-STR(1:CF-STRLEN)
                         TO CF-PRICE-NOTEUSD(1:CF-STRLEN)
                       MOVE CF-STRLEN TO CF-PRICE-NOTEUSDUSDLEN
                    END-IF
                 WHEN CF-KEYLEN = 10 AND CF-KEY(1:10) = "checked_on"
                    PERFORM CF-PRICE-REQUSD-STR
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                    MOVE CF-STR(1:CF-STRLEN)
                      TO CF-PRICE-CHECKED(1:CF-STRLEN)
                    MOVE CF-STRLEN TO CF-PRICE-CHECKEDLEN
                 WHEN OTHER
                    MOVE SPACES TO CF-ERR
                    STRING "invalid config schema: unknown field `"
                      CF-KEY(1:CF-KEYLEN) "`" DELIMITED BY SIZE
                      INTO CF-ERR
                    END-STRING
                    MOVE 1 TO CF-FAIL
                    EXIT PERFORM
              END-EVALUATE
           END-PERFORM
           IF CF-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF CF-PRICE-INUSDLEN = 0
              MOVE SPACES TO CF-ERR
              STRING
                "invalid config schema: missing" DELIMITED BY SIZE
                " field `input_usd`" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           IF CF-PRICE-OUTUSDLEN = 0
              MOVE SPACES TO CF-ERR
              STRING
                "invalid config schema: missing" DELIMITED BY SIZE
                " field `output_usd`" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           IF CF-PRICE-CHECKEDLEN = 0
              MOVE SPACES TO CF-ERR
              STRING
                "invalid config schema: missing" DELIMITED BY SIZE
                " field `checked_on`" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           EXIT.

       CF-PRICE-REQUSD-STR.
           CALL "JSON-TYPE" USING CF-CHILD CF-TYPE
           IF CF-TYPE NOT = 3
              MOVE SPACES TO CF-ERR
              STRING
                "invalid config schema: price." DELIMITED BY SIZE
                CF-KEY(1:CF-KEYLEN)
                " must be a string" DELIMITED BY SIZE INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-GET-STRING" USING CF-CHILD CF-STR 64
             CF-STRLEN CF-JERR
           IF CF-JERR NOT = SPACES
              MOVE SPACES TO CF-ERR
              STRING
                "invalid config schema: price s" DELIMITED BY SIZE
                "tring too long" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
           END-IF
           EXIT.

       CF-PRICE-OPT-STR.
           MOVE 0 TO CF-PRESENT CF-STRLEN
           CALL "JSON-TYPE" USING CF-CHILD CF-TYPE
           IF CF-TYPE = 7
              EXIT PARAGRAPH
           END-IF
           IF CF-TYPE NOT = 3
              MOVE SPACES TO CF-ERR
              STRING
                "invalid config schema: price." DELIMITED BY SIZE
                CF-KEY(1:CF-KEYLEN)
                " must be a string" DELIMITED BY SIZE INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-GET-STRING" USING CF-CHILD CF-STR 64
             CF-STRLEN CF-JERR
           IF CF-JERR NOT = SPACES
              MOVE SPACES TO CF-ERR
              STRING
                "invalid config schema: price s" DELIMITED BY SIZE
                "tring too long" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO CF-PRESENT
           EXIT.

       CF-PARSE-CONDITIONAL.
           CALL "JSON-TYPE" USING CF-PRICE-COND-NODE CF-TYPE
           IF CF-TYPE NOT = 2
              MOVE SPACES TO CF-ERR
              STRING
                "invalid config schema: conditi" DELIMITED BY SIZE
                "onal must be an array" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-ARRAY-COUNT" USING CF-PRICE-COND-NODE CF-CNT
           MOVE 0 TO CF-PRICE-COND-COUNT
           PERFORM VARYING CF-J FROM 1 BY 1 UNTIL CF-J > CF-CNT
              IF CF-PRICE-COND-COUNT >= 64
                 MOVE SPACES TO CF-ERR
                 STRING
                   "resource_limit: conditional pr" DELIMITED BY SIZE
                   "ices exceed 64" DELIMITED BY SIZE
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
                 EXIT PERFORM
              END-IF
              ADD 1 TO CF-PRICE-COND-COUNT
              CALL "JSON-ARRAY-AT" USING CF-PRICE-COND-NODE CF-J
                CF-ITEM
              CALL "JSON-TYPE" USING CF-ITEM CF-TYPE
              IF CF-TYPE NOT = 1
                 MOVE SPACES TO CF-ERR
                 STRING
                   "invalid config schema: conditi" DELIMITED BY SIZE
                   "onal entry must be an object" DELIMITED BY SIZE
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
                 EXIT PERFORM
              END-IF
              MOVE CF-ITEM TO CF-PC-ITEM
              PERFORM CF-PARSE-CONDITIONAL-ONE
              IF CF-FAIL = 1
                 EXIT PERFORM
              END-IF
           END-PERFORM
           EXIT.

       CF-PARSE-CONDITIONAL-ONE.
           CALL "JSON-OBJECT-COUNT" USING CF-PC-ITEM CF-CCNT
           PERFORM VARYING CF-CI FROM 1 BY 1 UNTIL CF-CI > CF-CCNT
              CALL "JSON-OBJECT-AT" USING CF-PC-ITEM CF-CI CF-CHILD
              CALL "JSON-GET-KEY" USING CF-CHILD CF-KEY 256
                CF-KEYLEN CF-JERR
              EVALUATE TRUE
                 WHEN CF-KEYLEN = 12 AND
                      CF-KEY(1:12) = "above_tokens"
                    PERFORM CF-U64-CHILD
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                 WHEN CF-KEYLEN = 4 AND CF-KEY(1:4) = "days"
                    PERFORM CF-COND-DAYS
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                 WHEN CF-KEYLEN = 5 AND CF-KEY(1:5) = "hours"
                    PERFORM CF-COND-HOURS
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                 WHEN CF-KEYLEN = 9 AND CF-KEY(1:9) = "input_usd"
                    PERFORM CF-COND-AMOUNT
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                 WHEN CF-KEYLEN = 16 AND
                      CF-KEY(1:16) = "cached_input_usd"
                    PERFORM CF-COND-AMOUNT
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                 WHEN CF-KEYLEN = 15 AND
                      CF-KEY(1:15) = "cache_write_usd"
                    PERFORM CF-COND-AMOUNT
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                 WHEN CF-KEYLEN = 10 AND CF-KEY(1:10) = "output_usd"
                    PERFORM CF-COND-AMOUNT
                    IF CF-FAIL = 1
                       EXIT PERFORM
                    END-IF
                 WHEN OTHER
                    MOVE SPACES TO CF-ERR
                    STRING "invalid config schema: unknown field `"
                      CF-KEY(1:CF-KEYLEN) "`" DELIMITED BY SIZE
                      INTO CF-ERR
                    END-STRING
                    MOVE 1 TO CF-FAIL
                    EXIT PERFORM
              END-EVALUATE
           END-PERFORM
           EXIT.

       CF-COND-AMOUNT.
           MOVE 0 TO CF-PRESENT
           CALL "JSON-TYPE" USING CF-CHILD CF-TYPE
           IF CF-TYPE = 7
              EXIT PARAGRAPH
           END-IF
           IF CF-TYPE NOT = 3
              MOVE SPACES TO CF-ERR
              STRING
                "invalid config schema: conditi" DELIMITED BY SIZE
                "onal price must be a string" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-GET-STRING" USING CF-CHILD CF-STR 64
             CF-STRLEN CF-JERR
           IF CF-JERR NOT = SPACES
              MOVE SPACES TO CF-ERR
              STRING
                "invalid config schema: conditi" DELIMITED BY SIZE
                "onal price too long" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE CF-STR(1:CF-STRLEN) TO CF-USD-TEXT(1:CF-STRLEN)
           MOVE CF-STRLEN TO CF-USD-TEXTLEN
           PERFORM CF-USD-PARSE
           IF CF-USD-OK NOT = 1
              MOVE SPACES TO CF-ERR
              STRING "route.price: " FUNCTION TRIM(CF-USD-ERR)
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
           END-IF
           EXIT.

       CF-COND-DAYS.
           CALL "JSON-TYPE" USING CF-CHILD CF-TYPE
           IF CF-TYPE NOT = 2
              MOVE SPACES TO CF-ERR
              STRING
                "invalid config schema: days mu" DELIMITED BY SIZE
                "st be an array" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-ARRAY-COUNT" USING CF-CHILD CF-CNT
           IF CF-CNT > 64
              MOVE SPACES TO CF-ERR
              STRING
                "resource_limit: price days exc" DELIMITED BY SIZE
                "eed 64" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING CF-K FROM 1 BY 1 UNTIL CF-K > CF-CNT
              CALL "JSON-ARRAY-AT" USING CF-CHILD CF-K CF-PC-CHILD
              CALL "JSON-TYPE" USING CF-PC-CHILD CF-TYPE
              IF CF-TYPE NOT = 3
                 MOVE SPACES TO CF-ERR
                 STRING
                   "invalid config schema: days mu" DELIMITED BY SIZE
                   "st contain strings" DELIMITED BY SIZE
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
                 EXIT PERFORM
              END-IF
           END-PERFORM
           EXIT.

       CF-COND-HOURS.
           CALL "JSON-TYPE" USING CF-CHILD CF-TYPE
           IF CF-TYPE NOT = 2
              MOVE SPACES TO CF-ERR
              STRING
                "invalid config schema: hours m" DELIMITED BY SIZE
                "ust be an array" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-ARRAY-COUNT" USING CF-CHILD CF-CNT
           IF CF-CNT > 64
              MOVE SPACES TO CF-ERR
              STRING
                "resource_limit: price hours ex" DELIMITED BY SIZE
                "ceed 64" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING CF-K FROM 1 BY 1 UNTIL CF-K > CF-CNT
              CALL "JSON-ARRAY-AT" USING CF-CHILD CF-K CF-PC-PAIR
              CALL "JSON-TYPE" USING CF-PC-PAIR CF-TYPE
              IF CF-TYPE NOT = 2
                 MOVE SPACES TO CF-ERR
                 STRING
                   "invalid config schema: hours e" DELIMITED BY SIZE
                   "ntries must be arrays" DELIMITED BY SIZE
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
                 EXIT PERFORM
              END-IF
              CALL "JSON-ARRAY-COUNT" USING CF-PC-PAIR CF-N
              IF CF-N NOT = 2
                 MOVE SPACES TO CF-ERR
                 STRING
                   "invalid config schema: hours e" DELIMITED BY SIZE
                   "ntries must have two strings" DELIMITED BY SIZE
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
                 EXIT PERFORM
              END-IF
              CALL "JSON-ARRAY-AT" USING CF-PC-PAIR 1 CF-PC-CHILD
              CALL "JSON-TYPE" USING CF-PC-CHILD CF-TYPE
              IF CF-TYPE NOT = 3
                 MOVE SPACES TO CF-ERR
                 STRING
                   "invalid config schema: hours e" DELIMITED BY SIZE
                   "ntries must contain strings" DELIMITED BY SIZE
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
                 EXIT PERFORM
              END-IF
              CALL "JSON-ARRAY-AT" USING CF-PC-PAIR 2 CF-PC-CHILD
              CALL "JSON-TYPE" USING CF-PC-CHILD CF-TYPE
              IF CF-TYPE NOT = 3
                 MOVE SPACES TO CF-ERR
                 STRING
                   "invalid config schema: hours e" DELIMITED BY SIZE
                   "ntries must contain strings" DELIMITED BY SIZE
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
                 EXIT PERFORM
              END-IF
           END-PERFORM
           EXIT.

       CF-USD-PARSE.
           MOVE 0 TO CF-USD-OK CF-PICOS
           MOVE SPACES TO CF-USD-ERR
           MOVE SPACES TO CF-USD-INT
           MOVE CF-USD-TEXT(1:CF-USD-TEXTLEN)
             TO CF-USD-INT(1:CF-USD-TEXTLEN)
           MOVE CF-USD-TEXTLEN TO CF-USD-INTLEN
           PERFORM CF-TRIM-USD
           IF CF-USD-INTLEN = 0
              MOVE "empty USD string" TO CF-USD-ERR
              EXIT PARAGRAPH
           END-IF
           IF CF-USD-INT(1:1) = "-"
              MOVE SPACES TO CF-USD-ERR
              STRING "negative USD rejected: """
                FUNCTION TRIM(CF-USD-INT) """" DELIMITED BY SIZE
                INTO CF-USD-ERR
              END-STRING
              EXIT PARAGRAPH
           END-IF
           IF CF-USD-INT(1:1) = "+"
              MOVE CF-USD-INT(2:CF-USD-INTLEN - 1)
                TO CF-USD-INT
              SUBTRACT 1 FROM CF-USD-INTLEN
           END-IF
           MOVE CF-USD-INT(1:CF-USD-INTLEN)
             TO CF-USD-PART(1:CF-USD-INTLEN)
           MOVE CF-USD-INTLEN TO CF-USD-PARTLEN
           PERFORM CF-LOWER-USD
           IF CF-USD-PART(1:CF-USD-PARTLEN) = "nan" OR
              CF-USD-PART(1:CF-USD-PARTLEN) = "inf" OR
              CF-USD-PART(1:CF-USD-PARTLEN) = "infinity"
              MOVE SPACES TO CF-USD-ERR
              STRING "non-finite USD rejected: """
                FUNCTION TRIM(CF-USD-INT) """" DELIMITED BY SIZE
                INTO CF-USD-ERR
              END-STRING
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO CF-USD-EXPPRES
           MOVE 0 TO CF-USD-EXP
           MOVE 0 TO CF-USD-K
           PERFORM VARYING CF-USD-I FROM 1 BY 1
              UNTIL CF-USD-I > CF-USD-PARTLEN
              IF CF-USD-PART(CF-USD-I:1) = "e"
                 MOVE CF-USD-I TO CF-USD-K
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF CF-USD-K > 0
              MOVE 1 TO CF-USD-EXPPRES
              MOVE CF-USD-PART(CF-USD-K + 1:CF-USD-PARTLEN - CF-USD-K)
                TO CF-USD-DIGITS
              COMPUTE CF-USD-DIGITSLEN = CF-USD-PARTLEN - CF-USD-K
              IF CF-USD-DIGITSLEN < 1 OR CF-USD-DIGITSLEN > 4
                 MOVE SPACES TO CF-USD-ERR
                 STRING "malformed USD exponent: """
                   FUNCTION TRIM(CF-USD-INT) """" DELIMITED BY SIZE
                   INTO CF-USD-ERR
                 END-STRING
                 EXIT PARAGRAPH
              END-IF
              PERFORM CF-PARSE-SIGNED-EXP
              IF CF-USD-OK = 0
                 MOVE SPACES TO CF-USD-ERR
                 STRING "malformed USD exponent: """
                   FUNCTION TRIM(CF-USD-INT) """" DELIMITED BY SIZE
                   INTO CF-USD-ERR
                 END-STRING
                 EXIT PARAGRAPH
              END-IF
              IF CF-USD-EXP < -30 OR CF-USD-EXP > 18
                 MOVE SPACES TO CF-USD-ERR
                 STRING "USD exponent out of safe range: """
                   FUNCTION TRIM(CF-USD-INT) """" DELIMITED BY SIZE
                   INTO CF-USD-ERR
                 END-STRING
                 EXIT PARAGRAPH
              END-IF
              SUBTRACT 1 FROM CF-USD-K
              MOVE CF-USD-PART(1:CF-USD-K) TO CF-USD-PART
              MOVE CF-USD-K TO CF-USD-PARTLEN
              MOVE 0 TO CF-USD-OK
           END-IF
           MOVE 0 TO CF-USD-INTLEN CF-USD-FRACLEN CF-USD-K
           MOVE 0 TO CF-USD-I
           PERFORM VARYING CF-USD-I FROM 1 BY 1
              UNTIL CF-USD-I > CF-USD-PARTLEN
              IF CF-USD-PART(CF-USD-I:1) = "."
                 MOVE CF-USD-I TO CF-USD-K
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF CF-USD-K > 0
              COMPUTE CF-USD-INTLEN = CF-USD-K - 1
              COMPUTE CF-USD-FRACLEN = CF-USD-PARTLEN - CF-USD-K
              IF CF-USD-INTLEN > 0
                 MOVE CF-USD-PART(1:CF-USD-INTLEN) TO CF-USD-INT
              ELSE
                 MOVE SPACES TO CF-USD-INT
              END-IF
              IF CF-USD-FRACLEN > 0
                 MOVE CF-USD-PART(CF-USD-K + 1:CF-USD-FRACLEN)
                   TO CF-USD-FRAC
              ELSE
                 MOVE SPACES TO CF-USD-FRAC
              END-IF
           ELSE
              MOVE CF-USD-PART(1:CF-USD-PARTLEN) TO CF-USD-INT
              MOVE CF-USD-PARTLEN TO CF-USD-INTLEN
           END-IF
           IF CF-USD-INTLEN = 0 AND CF-USD-FRACLEN = 0
              MOVE SPACES TO CF-USD-ERR
              STRING "malformed decimal USD: """
                FUNCTION TRIM(CF-USD-INT) """" DELIMITED BY SIZE
                INTO CF-USD-ERR
              END-STRING
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO CF-USD-OK
           PERFORM VARYING CF-USD-I FROM 1 BY 1
              UNTIL CF-USD-I > CF-USD-INTLEN
              MOVE CF-USD-INT(CF-USD-I:1) TO CF-USD-CH
              MOVE FUNCTION ORD(CF-USD-CH) TO CF-USD-ORD
              IF CF-USD-ORD < 49 OR CF-USD-ORD > 58
                 MOVE 0 TO CF-USD-OK
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF CF-USD-OK = 1
              PERFORM VARYING CF-USD-I FROM 1 BY 1
                 UNTIL CF-USD-I > CF-USD-FRACLEN
                 MOVE CF-USD-FRAC(CF-USD-I:1) TO CF-USD-CH
                 MOVE FUNCTION ORD(CF-USD-CH) TO CF-USD-ORD
                 IF CF-USD-ORD < 49 OR CF-USD-ORD > 58
                    MOVE 0 TO CF-USD-OK
                    EXIT PERFORM
                 END-IF
              END-PERFORM
           END-IF
           IF CF-USD-OK = 0
              MOVE SPACES TO CF-USD-ERR
              STRING "malformed decimal USD: """
                FUNCTION TRIM(CF-USD-INT) """" DELIMITED BY SIZE
                INTO CF-USD-ERR
              END-STRING
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO CF-USD-DIGITSLEN
           MOVE CF-USD-INT(1:CF-USD-INTLEN) TO CF-USD-DIGITS
           MOVE CF-USD-INTLEN TO CF-USD-DIGITSLEN
           IF CF-USD-FRACLEN > 0
              MOVE CF-USD-FRAC(1:CF-USD-FRACLEN)
                TO CF-USD-DIGITS(CF-USD-DIGITSLEN + 1:CF-USD-FRACLEN)
              ADD CF-USD-FRACLEN TO CF-USD-DIGITSLEN
           END-IF
           MOVE 0 TO CF-USD-I
           PERFORM VARYING CF-USD-I FROM 1 BY 1
              UNTIL CF-USD-I > CF-USD-DIGITSLEN OR
              CF-USD-DIGITS(CF-USD-I:1) NOT = "0"
              CONTINUE
           END-PERFORM
           IF CF-USD-I > CF-USD-DIGITSLEN
              MOVE 1 TO CF-USD-OK
              MOVE 0 TO CF-PICOS
              EXIT PARAGRAPH
           END-IF
           IF CF-USD-I > 1
              COMPUTE CF-USD-DIGITSLEN = CF-USD-DIGITSLEN - CF-USD-I + 1
              MOVE CF-USD-DIGITS(CF-USD-I:CF-USD-DIGITSLEN)
                TO CF-USD-DIGITS
           END-IF
           COMPUTE CF-USD-SHIFT = CF-USD-EXP - CF-USD-FRACLEN + 12
           IF CF-USD-SHIFT >= 0
              IF CF-USD-DIGITSLEN + CF-USD-SHIFT > 30
                 MOVE SPACES TO CF-USD-ERR
                 STRING "USD scale overflow: """
                   FUNCTION TRIM(CF-USD-INT) """" DELIMITED BY SIZE
                   INTO CF-USD-ERR
                 END-STRING
                 MOVE 0 TO CF-USD-OK
                 EXIT PARAGRAPH
              END-IF
              MOVE 0 TO CF-PICOS
              PERFORM VARYING CF-USD-I FROM 1 BY 1
                 UNTIL CF-USD-I > CF-USD-DIGITSLEN
                 MOVE CF-USD-DIGITS(CF-USD-I:1) TO CF-USD-CH
                 COMPUTE CF-PICOS = CF-PICOS * 10 +
                   FUNCTION ORD(CF-USD-CH) - 49
              END-PERFORM
              PERFORM VARYING CF-USD-I FROM 1 BY 1
                 UNTIL CF-USD-I > CF-USD-SHIFT
                 COMPUTE CF-PICOS = CF-PICOS * 10
              END-PERFORM
              MOVE 1 TO CF-USD-OK
              EXIT PARAGRAPH
           END-IF
           COMPUTE CF-USD-DROP = 0 - CF-USD-SHIFT
           IF CF-USD-DROP >= CF-USD-DIGITSLEN
              MOVE SPACES TO CF-USD-ERR
              STRING "USD precision finer than 1e-12 rejected: """
                FUNCTION TRIM(CF-USD-INT) """" DELIMITED BY SIZE
                INTO CF-USD-ERR
              END-STRING
              MOVE 0 TO CF-USD-OK
              EXIT PARAGRAPH
           END-IF
           COMPUTE CF-USD-KEEP = CF-USD-DIGITSLEN - CF-USD-DROP
           MOVE 0 TO CF-USD-DROP-NZ
           COMPUTE CF-USD-I = CF-USD-KEEP + 1
           PERFORM UNTIL CF-USD-I > CF-USD-DIGITSLEN
              IF CF-USD-DIGITS(CF-USD-I:1) NOT = "0"
                 MOVE 1 TO CF-USD-DROP-NZ
              END-IF
              ADD 1 TO CF-USD-I
           END-PERFORM
           IF CF-USD-DROP-NZ = 1
              MOVE SPACES TO CF-USD-ERR
              STRING "USD precision finer than 1e-12 rejected: """
                FUNCTION TRIM(CF-USD-INT) """" DELIMITED BY SIZE
                INTO CF-USD-ERR
              END-STRING
              MOVE 0 TO CF-USD-OK
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO CF-PICOS
           PERFORM VARYING CF-USD-I FROM 1 BY 1
              UNTIL CF-USD-I > CF-USD-KEEP
              MOVE CF-USD-DIGITS(CF-USD-I:1) TO CF-USD-CH
              COMPUTE CF-PICOS = CF-PICOS * 10 +
                FUNCTION ORD(CF-USD-CH) - 49
           END-PERFORM
           MOVE 1 TO CF-USD-OK
           EXIT.

       CF-TRIM-USD.
           MOVE 1 TO CF-USD-I
           PERFORM UNTIL CF-USD-I > CF-USD-INTLEN OR
              CF-USD-INT(CF-USD-I:1) NOT = SPACE
              ADD 1 TO CF-USD-I
           END-PERFORM
           IF CF-USD-I > CF-USD-INTLEN
              MOVE 0 TO CF-USD-INTLEN
              MOVE SPACES TO CF-USD-TEXT
              MOVE 0 TO CF-USD-TEXTLEN
              EXIT PARAGRAPH
           END-IF
           COMPUTE CF-USD-K = CF-USD-INTLEN - CF-USD-I + 1
           MOVE CF-USD-INT(CF-USD-I:CF-USD-K) TO CF-USD-PART
           MOVE CF-USD-K TO CF-USD-PARTLEN
           PERFORM UNTIL CF-USD-PARTLEN <= 0 OR
              CF-USD-PART(CF-USD-PARTLEN:1) NOT = SPACE
              SUBTRACT 1 FROM CF-USD-PARTLEN
           END-PERFORM
           MOVE SPACES TO CF-USD-INT
           IF CF-USD-PARTLEN > 0
              MOVE CF-USD-PART(1:CF-USD-PARTLEN)
                TO CF-USD-INT(1:CF-USD-PARTLEN)
           END-IF
           MOVE CF-USD-PARTLEN TO CF-USD-INTLEN
           MOVE CF-USD-PARTLEN TO CF-USD-TEXTLEN
           MOVE SPACES TO CF-USD-TEXT
           IF CF-USD-PARTLEN > 0
              MOVE CF-USD-PART(1:CF-USD-PARTLEN)
                TO CF-USD-TEXT(1:CF-USD-PARTLEN)
           END-IF
           EXIT.

       CF-LOWER-USD.
           PERFORM VARYING CF-USD-I FROM 1 BY 1
              UNTIL CF-USD-I > CF-USD-PARTLEN
              MOVE CF-USD-PART(CF-USD-I:1) TO CF-USD-CH
              MOVE FUNCTION ORD(CF-USD-CH) TO CF-USD-ORD
              IF CF-USD-ORD >= 65 AND CF-USD-ORD <= 90
                 COMPUTE CF-USD-ORD = CF-USD-ORD + 32
                 MOVE FUNCTION CHAR(CF-USD-ORD) TO CF-USD-CH
                 MOVE CF-USD-CH TO CF-USD-PART(CF-USD-I:1)
              END-IF
           END-PERFORM
           EXIT.

       CF-PARSE-SIGNED-EXP.
           MOVE 0 TO CF-USD-EXP CF-USD-OK
           MOVE 1 TO CF-USD-I
           MOVE 0 TO CF-USD-NEG
           IF CF-USD-I <= CF-USD-DIGITSLEN
              IF CF-USD-DIGITS(CF-USD-I:1) = "-"
                 MOVE 1 TO CF-USD-NEG
                 ADD 1 TO CF-USD-I
              ELSE
                 IF CF-USD-DIGITS(CF-USD-I:1) = "+"
                    ADD 1 TO CF-USD-I
                 END-IF
              END-IF
           END-IF
           IF CF-USD-I > CF-USD-DIGITSLEN
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO CF-USD-OK
           PERFORM UNTIL CF-USD-I > CF-USD-DIGITSLEN
              MOVE CF-USD-DIGITS(CF-USD-I:1) TO CF-USD-CH
              MOVE FUNCTION ORD(CF-USD-CH) TO CF-USD-ORD
              IF CF-USD-ORD < 49 OR CF-USD-ORD > 58
                 MOVE 0 TO CF-USD-OK
                 EXIT PARAGRAPH
              END-IF
              COMPUTE CF-USD-EXP = CF-USD-EXP * 10 +
                CF-USD-ORD - 49
              IF CF-USD-EXP > 9999
                 MOVE 0 TO CF-USD-OK
                 EXIT PARAGRAPH
              END-IF
              ADD 1 TO CF-USD-I
           END-PERFORM
           IF CF-USD-NEG = 1
              COMPUTE CF-USD-EXP = 0 - CF-USD-EXP
           END-IF
           EXIT.

       CF-DATE-VALID.
           MOVE 0 TO CF-DATE-OK
           IF CF-DATE-LEN NOT = 10
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING CF-I FROM 1 BY 1 UNTIL CF-I > 10
              MOVE CF-DATE-STR(CF-I:1) TO CF-CH
              MOVE FUNCTION ORD(CF-CH) TO CF-ORD
              IF CF-I = 5 OR CF-I = 8
                 IF CF-CH NOT = "-"
                    EXIT PARAGRAPH
                 END-IF
              ELSE
                 IF CF-ORD < 49 OR CF-ORD > 58
                    EXIT PARAGRAPH
                 END-IF
              END-IF
           END-PERFORM
           MOVE 0 TO CF-VAL
           PERFORM VARYING CF-I FROM 1 BY 1 UNTIL CF-I > 4
              COMPUTE CF-VAL = CF-VAL * 10 +
                FUNCTION ORD(CF-DATE-STR(CF-I:1)) - 49
           END-PERFORM
           MOVE CF-VAL TO CF-NUM
           MOVE 0 TO CF-VAL
           PERFORM VARYING CF-I FROM 6 BY 1 UNTIL CF-I > 7
              COMPUTE CF-VAL = CF-VAL * 10 +
                FUNCTION ORD(CF-DATE-STR(CF-I:1)) - 49
           END-PERFORM
           IF CF-VAL < 1 OR CF-VAL > 12
              EXIT PARAGRAPH
           END-IF
           MOVE CF-VAL TO CF-I
           MOVE 0 TO CF-J
           PERFORM VARYING CF-K FROM 9 BY 1 UNTIL CF-K > 10
              COMPUTE CF-J = CF-J * 10 +
                FUNCTION ORD(CF-DATE-STR(CF-K:1)) - 49
           END-PERFORM
           IF CF-J < 1
              EXIT PARAGRAPH
           END-IF
           EVALUATE CF-I
              WHEN 2
                 COMPUTE CF-K = 28
                 IF FUNCTION MOD(CF-NUM, 4) = 0 AND
                    (FUNCTION MOD(CF-NUM, 100) NOT = 0 OR
                     FUNCTION MOD(CF-NUM, 400) = 0)
                    MOVE 29 TO CF-K
                 END-IF
              WHEN 4
                 MOVE 30 TO CF-K
              WHEN 6
                 MOVE 30 TO CF-K
              WHEN 9
                 MOVE 30 TO CF-K
              WHEN 11
                 MOVE 30 TO CF-K
              WHEN OTHER
                 MOVE 31 TO CF-K
           END-EVALUATE
           IF CF-J <= CF-K
              MOVE 1 TO CF-DATE-OK
           END-IF
           EXIT.

       CF-IS-LOOPBACK.
           MOVE 0 TO CF-LOOPBACK
           MOVE CF-R-BASE(1:CF-R-BASELEN) TO CF-PATH-BUF(1:CF-R-BASELEN)
           MOVE CF-R-BASELEN TO CF-PATH-LEN
           IF CF-PATH-LEN > 7 AND
              CF-PATH-BUF(1:7) = "http://"
              COMPUTE CF-I = 8
           ELSE
              IF CF-PATH-LEN > 8 AND
                 CF-PATH-BUF(1:8) = "https://"
                 COMPUTE CF-I = 9
              ELSE
                 EXIT PARAGRAPH
              END-IF
           END-IF
           MOVE CF-I TO CF-J
           PERFORM UNTIL CF-J > CF-PATH-LEN OR
              CF-PATH-BUF(CF-J:1) = "/" OR
              CF-PATH-BUF(CF-J:1) = "?" OR
              CF-PATH-BUF(CF-J:1) = "#"
              ADD 1 TO CF-J
           END-PERFORM
           COMPUTE CF-N = CF-J - CF-I
           IF CF-N <= 0
              EXIT PARAGRAPH
           END-IF
           MOVE CF-PATH-BUF(CF-I:CF-N) TO CF-STR2(1:CF-N)
           MOVE CF-N TO CF-STR2LEN
           MOVE 0 TO CF-FLAG
           PERFORM VARYING CF-K FROM 1 BY 1 UNTIL CF-K > CF-STR2LEN
              IF CF-STR2(CF-K:1) = "@"
                 MOVE 1 TO CF-FLAG
              END-IF
           END-PERFORM
           IF CF-FLAG = 1
              EXIT PARAGRAPH
           END-IF
           IF CF-STR2(1:1) = "["
              MOVE 0 TO CF-FLAG
              MOVE 0 TO CF-K
              PERFORM VARYING CF-K FROM 2 BY 1
                 UNTIL CF-K > CF-STR2LEN OR
                 CF-STR2(CF-K:1) = "]"
                 CONTINUE
              END-PERFORM
              IF CF-K > CF-STR2LEN
                 EXIT PARAGRAPH
              END-IF
              IF CF-K - 2 NOT = 3 OR
                 CF-STR2(2:3) NOT = "::1"
                 EXIT PARAGRAPH
              END-IF
              IF CF-K = CF-STR2LEN
                 MOVE 1 TO CF-LOOPBACK
                 EXIT PARAGRAPH
              END-IF
              IF CF-STR2(CF-K + 1:1) NOT = ":"
                 EXIT PARAGRAPH
              END-IF
              COMPUTE CF-N = CF-STR2LEN - CF-K - 1
              IF CF-N < 1
                 EXIT PARAGRAPH
              END-IF
              MOVE 1 TO CF-FLAG
              COMPUTE CF-I = CF-K + 2
              PERFORM UNTIL CF-I > CF-STR2LEN
                 MOVE CF-STR2(CF-I:1) TO CF-CH
                 MOVE FUNCTION ORD(CF-CH) TO CF-ORD
                 IF CF-ORD < 49 OR CF-ORD > 58
                    MOVE 0 TO CF-FLAG
                 END-IF
                 ADD 1 TO CF-I
              END-PERFORM
              IF CF-FLAG = 1
                 MOVE 1 TO CF-LOOPBACK
              END-IF
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO CF-K
           PERFORM VARYING CF-I FROM 1 BY 1 UNTIL CF-I > CF-STR2LEN
              IF CF-STR2(CF-I:1) = ":"
                 IF CF-K NOT = 0
                    EXIT PARAGRAPH
                 END-IF
                 MOVE CF-I TO CF-K
              END-IF
           END-PERFORM
           IF CF-K > 0
              COMPUTE CF-N = CF-K - 1
              IF CF-N < 1
                 EXIT PARAGRAPH
              END-IF
              COMPUTE CF-J = CF-STR2LEN - CF-K
              IF CF-J < 1
                 EXIT PARAGRAPH
              END-IF
              MOVE 1 TO CF-FLAG
              COMPUTE CF-I = CF-K + 1
              PERFORM UNTIL CF-I > CF-STR2LEN
                 MOVE CF-STR2(CF-I:1) TO CF-CH
                 MOVE FUNCTION ORD(CF-CH) TO CF-ORD
                 IF CF-ORD < 49 OR CF-ORD > 58
                    MOVE 0 TO CF-FLAG
                 END-IF
                 ADD 1 TO CF-I
              END-PERFORM
              IF CF-FLAG = 0
                 EXIT PARAGRAPH
              END-IF
           ELSE
              MOVE CF-STR2LEN TO CF-N
           END-IF
           IF CF-N = 9 AND CF-STR2(1:9) = "127.0.0.1"
              MOVE 1 TO CF-LOOPBACK
              EXIT PARAGRAPH
           END-IF
           IF CF-N = 9
              MOVE FUNCTION LOWER-CASE(CF-STR2(1:9)) TO CF-TMP(1:9)
              IF CF-TMP(1:9) = "localhost"
                 MOVE 1 TO CF-LOOPBACK
              END-IF
           END-IF
           EXIT.

       CF-IS-OPENROUTER.
           MOVE 0 TO CF-FLAG
           MOVE CF-R-BASE(1:CF-R-BASELEN) TO CF-PATH-BUF(1:CF-R-BASELEN)
           MOVE CF-R-BASELEN TO CF-PATH-LEN
           MOVE 0 TO CF-I
           PERFORM VARYING CF-K FROM 1 BY 1
              UNTIL CF-K > CF-PATH-LEN - 2
              IF CF-PATH-BUF(CF-K:3) = "://"
                 COMPUTE CF-I = CF-K + 3
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF CF-I = 0 OR CF-I > CF-PATH-LEN
              EXIT PARAGRAPH
           END-IF
           MOVE CF-I TO CF-J
           PERFORM UNTIL CF-J > CF-PATH-LEN OR
              CF-PATH-BUF(CF-J:1) = "/" OR
              CF-PATH-BUF(CF-J:1) = ":" OR
              CF-PATH-BUF(CF-J:1) = "?" OR
              CF-PATH-BUF(CF-J:1) = "#"
              ADD 1 TO CF-J
           END-PERFORM
           COMPUTE CF-N = CF-J - CF-I
           IF CF-N < 1
              EXIT PARAGRAPH
           END-IF
           MOVE CF-PATH-BUF(CF-I:CF-N) TO CF-STR2(1:CF-N)
           MOVE CF-N TO CF-STR2LEN
           PERFORM UNTIL CF-STR2LEN <= 0 OR
              CF-STR2(CF-STR2LEN:1) NOT = "."
              SUBTRACT 1 FROM CF-STR2LEN
           END-PERFORM
           IF CF-STR2LEN > 0
              MOVE FUNCTION LOWER-CASE(CF-STR2(1:CF-STR2LEN))
                TO CF-TMP(1:CF-STR2LEN)
           END-IF
           IF CF-STR2LEN = 13 AND CF-TMP(1:13) = "openrouter.ai"
              MOVE 1 TO CF-FLAG
           ELSE
              IF CF-STR2LEN > 13 AND
                 CF-TMP(CF-STR2LEN - 13:14) = ".openrouter.ai"
                 MOVE 1 TO CF-FLAG
              END-IF
           END-IF
           EXIT.

       CF-PATH-CONTAINS.
           MOVE 0 TO CF-FLAG
           IF CF-STR2LEN < 1 OR CF-STR2(1:1) NOT = "/"
              EXIT PARAGRAPH
           END-IF
           IF CF-PATH-LEN < CF-STR2LEN
              EXIT PARAGRAPH
           END-IF
           IF CF-PATH-BUF(1:CF-STR2LEN) NOT = CF-STR2(1:CF-STR2LEN)
              EXIT PARAGRAPH
           END-IF
           IF CF-PATH-LEN = CF-STR2LEN OR CF-STR2LEN = 1
              MOVE 1 TO CF-FLAG
              EXIT PARAGRAPH
           END-IF
           IF CF-PATH-BUF(CF-STR2LEN + 1:1) = "/"
              MOVE 1 TO CF-FLAG
           END-IF
           EXIT.

       CF-ALLOWED-BASE-URL.
           MOVE 1 TO CF-FLAG
           PERFORM VARYING CF-I FROM 1 BY 1 UNTIL CF-I > CF-R-BASELEN
              MOVE CF-R-BASE(CF-I:1) TO CF-CH
              MOVE FUNCTION ORD(CF-CH) TO CF-ORD
              IF NOT ((CF-ORD >= 49 AND CF-ORD <= 58) OR
                 (CF-ORD >= 66 AND CF-ORD <= 91) OR
                 (CF-ORD >= 98 AND CF-ORD <= 123) OR
                 CF-CH = "-" OR CF-CH = "." OR CF-CH = "_" OR
                 CF-CH = "~" OR CF-CH = "/" OR CF-CH = ":" OR
                 CF-CH = "[" OR CF-CH = "]")
                 MOVE 0 TO CF-FLAG
              END-IF
           END-PERFORM
           MOVE 0 TO CF-DOTDOT
           MOVE 1 TO CF-I
           PERFORM UNTIL CF-I > CF-R-BASELEN
              IF CF-R-BASE(CF-I:1) = "/"
                 ADD 1 TO CF-I
              ELSE
                 MOVE CF-I TO CF-J
                 PERFORM UNTIL CF-J > CF-R-BASELEN OR
                    CF-R-BASE(CF-J:1) = "/"
                    ADD 1 TO CF-J
                 END-PERFORM
                 IF CF-J - CF-I = 2 AND
                    CF-R-BASE(CF-I:2) = ".."
                    MOVE 1 TO CF-DOTDOT
                 END-IF
                 MOVE CF-J TO CF-I
              END-IF
           END-PERFORM
           IF CF-DOTDOT = 1
              MOVE 0 TO CF-FLAG
           END-IF
           EXIT.

       CF-VALIDATE-EFFORT.
           MOVE 0 TO CF-EFFORT-OK
           IF CF-R-EFFORT-PRESENT = 1
              IF CF-R-EFFORTLEN = 0 OR
                 CF-R-EFFORTLEN > 64
                 MOVE 1 TO CF-EFFORT-OK
              ELSE
                 PERFORM VARYING CF-I FROM 1 BY 1
                    UNTIL CF-I > CF-R-EFFORTLEN
                    MOVE CF-R-EFFORT(CF-I:1) TO CF-CH
                    MOVE FUNCTION ORD(CF-CH) TO CF-ORD
                    IF CF-ORD < 98 OR CF-ORD > 123
                       MOVE 1 TO CF-EFFORT-OK
                    END-IF
                 END-PERFORM
                 IF CF-R-EFFORTLEN = 7 AND
                    CF-R-EFFORT(1:7) = "default"
                    MOVE 1 TO CF-EFFORT-OK
                 END-IF
              END-IF
           END-IF
           PERFORM VARYING CF-J FROM 1 BY 1
              UNTIL CF-J > CF-R-EFFORTS-COUNT
              IF CF-R-EF-LEN(CF-J) = 0 OR
                 CF-R-EF-LEN(CF-J) > 64
                 MOVE 1 TO CF-EFFORT-OK
              ELSE
                 PERFORM VARYING CF-I FROM 1 BY 1
                    UNTIL CF-I > CF-R-EF-LEN(CF-J)
                    MOVE CF-R-EF-TEXT(CF-J)(CF-I:1) TO CF-CH
                    MOVE FUNCTION ORD(CF-CH) TO CF-ORD
                    IF CF-ORD < 98 OR CF-ORD > 123
                       MOVE 1 TO CF-EFFORT-OK
                    END-IF
                 END-PERFORM
                 IF CF-R-EF-LEN(CF-J) = 7 AND
                    CF-R-EF-TEXT(CF-J)(1:7) = "default"
                    MOVE 1 TO CF-EFFORT-OK
                 END-IF
              END-IF
           END-PERFORM
           IF CF-EFFORT-OK = 1
              MOVE SPACES TO CF-ERR
              STRING
                "route.reasoning_effort and rou" DELIMITED BY SIZE
                "te.efforts must be simple word" DELIMITED BY SIZE
                "s such as ""low""" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           IF CF-R-EFFORT-PRESENT = 1
              IF CF-R-EFFORTS-COUNT = 0 AND
                 CF-REFUSES-EFFORTS = 0
                 MOVE SPACES TO CF-ERR
                 STRING
                   "route.reasoning_effort require" DELIMITED BY SIZE
                   "s route.efforts, the efforts s" DELIMITED BY SIZE
                   "upported by the model" DELIMITED BY SIZE
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
                 EXIT PARAGRAPH
              END-IF
              IF CF-R-EFFORTS-COUNT > 0
                 MOVE 0 TO CF-FLAG
                 PERFORM VARYING CF-J FROM 1 BY 1
                    UNTIL CF-J > CF-R-EFFORTS-COUNT
                    IF CF-R-EF-LEN(CF-J) = CF-R-EFFORTLEN AND
                       CF-R-EF-TEXT(CF-J)(1:CF-R-EFFORTLEN) =
                       CF-R-EFFORT(1:CF-R-EFFORTLEN)
                       MOVE 1 TO CF-FLAG
                    END-IF
                 END-PERFORM
                 IF CF-FLAG = 0
                    MOVE SPACES TO CF-ERR
                    STRING "route.reasoning_effort """
                      FUNCTION TRIM(CF-R-EFFORT)
                      """ is not listed in route.efforts"
                      INTO CF-ERR
                    END-STRING
                    MOVE 1 TO CF-FAIL
                    EXIT PARAGRAPH
                 END-IF
              END-IF
           END-IF
           EXIT.

       CF-LOOKS-LIKE-KEY.
           MOVE 0 TO CF-LOOKS-KEY
           PERFORM CF-KEY-NAME-LOOKS
           IF CF-LOOKS-KEY = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO CF-WALK-TOP
           MOVE CF-NODE3 TO CF-WK-NODE(1)
           PERFORM UNTIL CF-WALK-TOP = 0 OR CF-LOOKS-KEY = 1
              MOVE CF-WK-NODE(CF-WALK-TOP) TO CF-NODE2
              SUBTRACT 1 FROM CF-WALK-TOP
              CALL "JSON-TYPE" USING CF-NODE2 CF-TYPE
              EVALUATE CF-TYPE
                 WHEN 3
                    CALL "JSON-GET-STRING" USING CF-NODE2 CF-STR
                      4096 CF-STRLEN CF-JERR
                    IF CF-JERR = SPACES AND CF-STRLEN >= 3
                       IF CF-STR(1:3) = "sk-"
                          MOVE 1 TO CF-LOOKS-KEY
                       END-IF
                       IF CF-STRLEN >= 7 AND
                          CF-STR(1:7) = "Bearer "
                          MOVE 1 TO CF-LOOKS-KEY
                       END-IF
                    END-IF
                 WHEN 2
                    CALL "JSON-ARRAY-COUNT" USING CF-NODE2 CF-CNT
                    PERFORM VARYING CF-J FROM 1 BY 1
                       UNTIL CF-J > CF-CNT
                       CALL "JSON-ARRAY-AT" USING CF-NODE2 CF-J CF-CHILD
                       IF CF-WALK-TOP < 1024
                          ADD 1 TO CF-WALK-TOP
                          MOVE CF-CHILD TO CF-WK-NODE(CF-WALK-TOP)
                       END-IF
                    END-PERFORM
                 WHEN 1
                    CALL "JSON-OBJECT-COUNT" USING CF-NODE2 CF-CNT
                    PERFORM VARYING CF-J FROM 1 BY 1
                       UNTIL CF-J > CF-CNT
                       CALL "JSON-OBJECT-AT"
                         USING CF-NODE2 CF-J CF-CHILD
                       CALL "JSON-GET-KEY" USING CF-CHILD CF-KEY-NAME
                         256 CF-KEY-NAMELEN CF-JERR
                       PERFORM CF-KEY-NAME-LOOKS
                       IF CF-LOOKS-KEY = 1
                          EXIT PERFORM
                       END-IF
                       IF CF-WALK-TOP < 1024
                          ADD 1 TO CF-WALK-TOP
                          MOVE CF-CHILD TO CF-WK-NODE(CF-WALK-TOP)
                       END-IF
                    END-PERFORM
              END-EVALUATE
           END-PERFORM
           EXIT.

       CF-KEY-NAME-LOOKS.
           MOVE SPACES TO CF-KEY-LOWER
           MOVE FUNCTION LOWER-CASE(CF-KEY-NAME(1:CF-KEY-NAMELEN))
             TO CF-KEY-LOWER(1:CF-KEY-NAMELEN)
           MOVE CF-KEY-NAMELEN TO CF-KEY-LOWERLEN
           PERFORM VARYING CF-I FROM 1 BY 1
              UNTIL CF-I > CF-KEY-LOWERLEN
              IF CF-KEY-LOWER(CF-I:1) = "-"
                 MOVE "_" TO CF-KEY-LOWER(CF-I:1)
              END-IF
           END-PERFORM
           IF CF-KEY-LOWERLEN = 0
              EXIT PARAGRAPH
           END-IF
           IF CF-KEY-LOWER(1:CF-KEY-LOWERLEN) = "token" OR
              CF-KEY-LOWER(1:CF-KEY-LOWERLEN) = "auth" OR
              CF-KEY-LOWER(1:CF-KEY-LOWERLEN) = "key"
              MOVE 1 TO CF-LOOKS-KEY
              EXIT PARAGRAPH
           END-IF
           MOVE "api_key" TO CF-STR2
           MOVE 7 TO CF-STR2LEN
           PERFORM CF-HAS-NEEDLE
           IF CF-FLAG = 1
              MOVE 1 TO CF-LOOKS-KEY
              EXIT PARAGRAPH
           END-IF
           MOVE "apikey" TO CF-STR2
           MOVE 6 TO CF-STR2LEN
           PERFORM CF-HAS-NEEDLE
           IF CF-FLAG = 1
              MOVE 1 TO CF-LOOKS-KEY
              EXIT PARAGRAPH
           END-IF
           MOVE "authorization" TO CF-STR2
           MOVE 13 TO CF-STR2LEN
           PERFORM CF-HAS-NEEDLE
           IF CF-FLAG = 1
              MOVE 1 TO CF-LOOKS-KEY
              EXIT PARAGRAPH
           END-IF
           MOVE "secret" TO CF-STR2
           MOVE 6 TO CF-STR2LEN
           PERFORM CF-HAS-NEEDLE
           IF CF-FLAG = 1
              MOVE 1 TO CF-LOOKS-KEY
              EXIT PARAGRAPH
           END-IF
           MOVE "password" TO CF-STR2
           MOVE 8 TO CF-STR2LEN
           PERFORM CF-HAS-NEEDLE
           IF CF-FLAG = 1
              MOVE 1 TO CF-LOOKS-KEY
              EXIT PARAGRAPH
           END-IF
           MOVE "credential" TO CF-STR2
           MOVE 10 TO CF-STR2LEN
           PERFORM CF-HAS-NEEDLE
           IF CF-FLAG = 1
              MOVE 1 TO CF-LOOKS-KEY
              EXIT PARAGRAPH
           END-IF
           MOVE "access_token" TO CF-STR2
           MOVE 12 TO CF-STR2LEN
           PERFORM CF-HAS-NEEDLE
           IF CF-FLAG = 1
              MOVE 1 TO CF-LOOKS-KEY
           END-IF
           EXIT.

       CF-HAS-NEEDLE.
           MOVE 0 TO CF-FLAG
           IF CF-STR2LEN = 0 OR CF-STR2LEN > CF-KEY-LOWERLEN
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING CF-I FROM 1 BY 1
              UNTIL CF-I > CF-KEY-LOWERLEN - CF-STR2LEN + 1
              IF CF-KEY-LOWER(CF-I:CF-STR2LEN) =
                 CF-STR2(1:CF-STR2LEN)
                 MOVE 1 TO CF-FLAG
                 EXIT PARAGRAPH
              END-IF
           END-PERFORM
           EXIT.

       CF-VALIDATE-REQUEST.
           IF CF-R-REQUEST-PRESENT NOT = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING CF-QI FROM 1 BY 1
              UNTIL CF-QI > CF-R-REQUEST-COUNT
              CALL "JSON-OBJECT-AT" USING CF-R-REQUEST-NODE CF-QI
                CF-CHILD
              CALL "JSON-GET-KEY" USING CF-CHILD CF-KEY 256
                CF-KEYLEN CF-JERR
              PERFORM CF-REQ-KEY-CHECK
              IF CF-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
              MOVE CF-CHILD TO CF-NODE3
              MOVE CF-KEY(1:CF-KEYLEN) TO CF-KEY-NAME(1:CF-KEYLEN)
              MOVE CF-KEYLEN TO CF-KEY-NAMELEN
              PERFORM CF-LOOKS-LIKE-KEY
              IF CF-LOOKS-KEY = 1
                 MOVE SPACES TO CF-ERR
                 STRING
                   "route.request looks as if it held" DELIMITED BY SIZE
                   " a key, and it is kept with each " DELIMITED BY SIZE
                   "thread; a key belongs into the fi" DELIMITED BY SIZE
                   "le that route.credential_file nam" DELIMITED BY SIZE
                   "es" DELIMITED BY SIZE
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
                 EXIT PARAGRAPH
              END-IF
           END-PERFORM
           IF CF-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE "provider" TO CF-KEY
           MOVE 8 TO CF-KEYLEN
           CALL "JSON-FIND" USING CF-R-REQUEST-NODE CF-KEY CF-KEYLEN
             CF-CHILD
           IF CF-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING CF-CHILD CF-TYPE
           IF CF-TYPE NOT = 1
              MOVE SPACES TO CF-ERR
              STRING
                "route.request.provider must be" DELIMITED BY SIZE
                " an object" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE CF-CHILD TO CF-NODE2
           CALL "JSON-OBJECT-COUNT" USING CF-NODE2 CF-CNT
           PERFORM VARYING CF-I FROM 1 BY 1 UNTIL CF-I > CF-CNT
              CALL "JSON-OBJECT-AT" USING CF-NODE2 CF-I CF-CHILD
              CALL "JSON-GET-KEY" USING CF-CHILD CF-KEY 256
                CF-KEYLEN CF-JERR
              IF (CF-KEYLEN = 4 AND CF-KEY(1:4) = "only") OR
                 (CF-KEYLEN = 5 AND CF-KEY(1:5) = "order") OR
                 (CF-KEYLEN = 15 AND
                  CF-KEY(1:15) = "allow_fallbacks") OR
                 (CF-KEYLEN = 18 AND
                  CF-KEY(1:18) = "require_parameters")
                 MOVE SPACES TO CF-ERR
                 STRING "route.request.provider."
                   CF-KEY(1:CF-KEYLEN)
                   " is set by Skein, from route.provider_only"
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
                 EXIT PARAGRAPH
              END-IF
           END-PERFORM
           EXIT.

       CF-REQ-KEY-CHECK.
           EVALUATE TRUE
              WHEN (CF-KEYLEN = 5 AND CF-KEY(1:5) = "model") OR
                 (CF-KEYLEN = 8 AND CF-KEY(1:8) = "messages") OR
                 (CF-KEYLEN = 5 AND CF-KEY(1:5) = "input") OR
                 (CF-KEYLEN = 6 AND CF-KEY(1:6) = "system") OR
                 (CF-KEYLEN = 12 AND
                  CF-KEY(1:12) = "instructions") OR
                 (CF-KEYLEN = 6 AND CF-KEY(1:6) = "stream") OR
                 (CF-KEYLEN = 14 AND
                  CF-KEY(1:14) = "stream_options") OR
                 (CF-KEYLEN = 10 AND CF-KEY(1:10) = "max_tokens") OR
                 (CF-KEYLEN = 21 AND
                  CF-KEY(1:21) = "max_completion_tokens") OR
                 (CF-KEYLEN = 17 AND
                  CF-KEY(1:17) = "max_output_tokens") OR
                 (CF-KEYLEN = 9 AND CF-KEY(1:9) = "reasoning") OR
                 (CF-KEYLEN = 16 AND
                  CF-KEY(1:16) = "reasoning_effort") OR
                 (CF-KEYLEN = 12 AND
                  CF-KEY(1:12) = "service_tier") OR
                 (CF-KEYLEN = 13 AND
                  CF-KEY(1:13) = "cache_control") OR
                 (CF-KEYLEN = 5 AND CF-KEY(1:5) = "usage") OR
                 (CF-KEYLEN = 1 AND CF-KEY(1:1) = "n") OR
                 (CF-KEYLEN = 4 AND CF-KEY(1:4) = "last")
                 MOVE SPACES TO CF-ERR
                 STRING "route.request." CF-KEY(1:CF-KEYLEN)
                   " is set by Skein or has its own setting"
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
              WHEN (CF-KEYLEN = 6 AND CF-KEY(1:6) = "models") OR
                 (CF-KEYLEN = 9 AND CF-KEY(1:9) = "fallbacks") OR
                 (CF-KEYLEN = 5 AND CF-KEY(1:5) = "route") OR
                 (CF-KEYLEN = 6 AND CF-KEY(1:6) = "preset") OR
                 (CF-KEYLEN = 10 AND CF-KEY(1:10) = "transforms") OR
                 (CF-KEYLEN = 18 AND
                  CF-KEY(1:18) = "context_management") OR
                 (CF-KEYLEN = 6 AND CF-KEY(1:6) = "prompt")
                 MOVE SPACES TO CF-ERR
                 STRING "route.request." CF-KEY(1:CF-KEYLEN)
                   " could change what is sent or which model answers"
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
              WHEN (CF-KEYLEN = 5 AND CF-KEY(1:5) = "tools") OR
                 (CF-KEYLEN = 11 AND
                  CF-KEY(1:11) = "tool_choice") OR
                 (CF-KEYLEN = 9 AND CF-KEY(1:9) = "functions") OR
                 (CF-KEYLEN = 13 AND
                  CF-KEY(1:13) = "function_call") OR
                 (CF-KEYLEN = 7 AND CF-KEY(1:7) = "plugins") OR
                 (CF-KEYLEN = 18 AND
                  CF-KEY(1:18) = "web_search_options") OR
                 (CF-KEYLEN = 17 AND
                  CF-KEY(1:17) = "search_parameters") OR
                 (CF-KEYLEN = 13 AND
                  CF-KEY(1:13) = "enable_search")
                 MOVE SPACES TO CF-ERR
                 STRING "route.request." CF-KEY(1:CF-KEYLEN)
                   " could cause the provider to do more than answer"
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
           END-EVALUATE
           EXIT.

       CF-VALIDATE-ROUTE.
           MOVE 0 TO CF-FAIL
           IF CF-R-BILLINGLEN = 7 AND
              CF-R-BILLING(1:7) = "metered"
              CONTINUE
           ELSE
              IF CF-R-BILLINGLEN = 12 AND
                 CF-R-BILLING(1:12) = "subscription"
                 CONTINUE
              ELSE
                 IF CF-R-BILLINGLEN = 5 AND
                    CF-R-BILLING(1:5) = "local"
                    CONTINUE
                 ELSE
                    MOVE SPACES TO CF-ERR
                    STRING
                      "invalid config schema: unknown" DELIMITED BY SIZE
                      " billing variant `" DELIMITED BY SIZE
                      FUNCTION TRIM(CF-R-BILLING) "`"
                      INTO CF-ERR
                    END-STRING
                    MOVE 1 TO CF-FAIL
                    EXIT PARAGRAPH
                 END-IF
              END-IF
           END-IF
           IF CF-R-BASELEN = 0
              MOVE SPACES TO CF-ERR
              STRING
                "invalid route.base_url (must start w" DELIMITED BY SIZE
                "ith http:// or https://): """ DELIMITED BY SIZE
                FUNCTION TRIM(CF-R-BASE) """"
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           IF NOT ((CF-R-BASELEN >= 7 AND
              CF-R-BASE(1:7) = "http://") OR
              (CF-R-BASELEN >= 8 AND
               CF-R-BASE(1:8) = "https://"))
              MOVE SPACES TO CF-ERR
              STRING
                "invalid route.base_url (must start w" DELIMITED BY SIZE
                "ith http:// or https://): """ DELIMITED BY SIZE
                FUNCTION TRIM(CF-R-BASE) """"
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           IF CF-R-MODELLEN = 0
              MOVE "route.model must be non-empty" TO CF-ERR
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           IF CF-R-TIMEOUT < 1 OR CF-R-TIMEOUT > 600
              MOVE CF-R-TIMEOUT TO CF-VAL
              PERFORM CF-FMT-NUMBER
              MOVE SPACES TO CF-ERR
              STRING "route.timeout_seconds out of bounds (1..=600): "
                FUNCTION TRIM(CF-FMT-S) DELIMITED BY SIZE INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           IF CF-R-CRED-PRESENT = 1 AND
              (CF-R-CREDLEN < 1 OR CF-R-CRED(1:1) NOT = "/")
              MOVE SPACES TO CF-ERR
              STRING
                "route.credential_file must be " DELIMITED BY SIZE
                "an absolute path" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING CF-I FROM 1 BY 1
              UNTIL CF-I > CF-R-PROVONLY-COUNT
              MOVE CF-R-PO-TEXT(CF-I) TO CF-STR2
              MOVE CF-R-PO-LEN(CF-I) TO CF-STR2LEN
              PERFORM CF-BLANK-CHECK
              IF CF-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
           END-PERFORM
           IF CF-R-EXPPROV-PRESENT = 1
              MOVE CF-R-EXPPROV TO CF-STR2
              MOVE CF-R-EXPPROVLEN TO CF-STR2LEN
              PERFORM CF-BLANK-CHECK
              IF CF-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
           END-IF
           IF CF-R-EXPMODEL-PRESENT = 1
              MOVE CF-R-EXPMODEL TO CF-STR2
              MOVE CF-R-EXPMODELLEN TO CF-STR2LEN
              PERFORM CF-BLANK-CHECK
              IF CF-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
           END-IF
           PERFORM CF-ALLOWED-BASE-URL
           IF CF-FLAG = 0
              MOVE SPACES TO CF-ERR
              STRING
                "route.base_url can contain onl" DELIMITED BY SIZE
                "y a host, a port and a simple " DELIMITED BY SIZE
                "path" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           PERFORM CF-VALIDATE-REQUEST
           IF CF-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF CF-R-CLAUDE-PRESENT = 1
              PERFORM CF-VALIDATE-CLAUDE-CODE
              EXIT PARAGRAPH
           END-IF
           IF CF-R-BILLINGLEN = 12 AND
              CF-R-BILLING(1:12) = "subscription"
              PERFORM CF-VALIDATE-SUBSCRIPTION
              EXIT PARAGRAPH
           END-IF
           IF CF-R-CREDITS-PRESENT = 1
              MOVE SPACES TO CF-ERR
              STRING
                "credits_blocked_on applies onl" DELIMITED BY SIZE
                "y to subscription routes" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO CF-REFUSES-EFFORTS
           PERFORM CF-VALIDATE-EFFORT
           IF CF-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF CF-R-TIER-PRESENT = 1
              IF CF-R-PROVONLY-COUNT = 0 OR
                 CF-R-BILLINGLEN NOT = 7 OR
                 CF-R-BILLING(1:7) NOT = "metered"
                 MOVE SPACES TO CF-ERR
                 STRING
                   "service_tier requires a metere" DELIMITED BY SIZE
                   "d OpenRouter route with route." DELIMITED BY SIZE
                   "provider_only" DELIMITED BY SIZE
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
                 EXIT PARAGRAPH
              END-IF
              IF NOT ((CF-R-TIERLEN = 7 AND
                 CF-R-TIER(1:7) = "default") OR
                 (CF-R-TIERLEN = 4 AND CF-R-TIER(1:4) = "flex") OR
                 (CF-R-TIERLEN = 8 AND
                  CF-R-TIER(1:8) = "priority"))
                 MOVE SPACES TO CF-ERR
                 STRING
                   "route.service_tier must be defaul" DELIMITED BY SIZE
                   "t, flex or priority, not """ DELIMITED BY SIZE
                   FUNCTION TRIM(CF-R-TIER) """"
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
                 EXIT PARAGRAPH
              END-IF
           END-IF
           IF CF-R-PROMPTCACHE = 1 AND CF-R-PROVONLY-COUNT = 0
              MOVE SPACES TO CF-ERR
              STRING
                "prompt_cache requires an OpenR" DELIMITED BY SIZE
                "outer route with route.provide" DELIMITED BY SIZE
                "r_only" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           PERFORM CF-IS-LOOPBACK
           IF CF-LOOPBACK = 1
              EXIT PARAGRAPH
           END-IF
           IF CF-R-BASELEN < 8 OR
              CF-R-BASE(1:8) NOT = "https://"
              MOVE SPACES TO CF-ERR
              STRING
                "route.base_url must use https:" DELIMITED BY SIZE
                "// unless it is a loopback add" DELIMITED BY SIZE
                "ress" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO CF-FLAG
           PERFORM VARYING CF-I FROM 9 BY 1 UNTIL CF-I > CF-R-BASELEN
              IF CF-R-BASE(CF-I:1) = "/"
                 EXIT PERFORM
              END-IF
              ADD 1 TO CF-FLAG
           END-PERFORM
           IF CF-FLAG = 0
              MOVE SPACES TO CF-ERR
              STRING
                "route.base_url must contain a " DELIMITED BY SIZE
                "host" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           IF CF-R-BILLINGLEN = 5 AND CF-R-BILLING(1:5) = "local"
              MOVE SPACES TO CF-ERR
              STRING
                "route.billing ""local"" requir" DELIMITED BY SIZE
                "es a loopback address" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           IF CF-R-CRED-PRESENT NOT = 1
              MOVE SPACES TO CF-ERR
              STRING
                "a metered route requires route" DELIMITED BY SIZE
                ".credential_file" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           PERFORM CF-IS-OPENROUTER
           IF CF-FLAG = 1 AND
              (CF-R-PROVONLY-COUNT = 0 OR
               CF-R-EXPPROV-PRESENT NOT = 1)
              MOVE SPACES TO CF-ERR
              STRING
                "an OpenRouter route needs route.prov" DELIMITED BY SIZE
                "ider_only and route.expected_respons" DELIMITED BY SIZE
                "e_provider, or it could be served by" DELIMITED BY SIZE
                " anyone" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           EXIT.

       CF-BLANK-CHECK.
           MOVE 0 TO CF-FLAG
           PERFORM VARYING CF-J FROM 1 BY 1 UNTIL CF-J > CF-STR2LEN
              IF CF-STR2(CF-J:1) NOT = SPACE
                 MOVE 1 TO CF-FLAG
              END-IF
           END-PERFORM
           IF CF-FLAG = 0
              MOVE SPACES TO CF-ERR
              STRING
                "a pinned provider or model nam" DELIMITED BY SIZE
                "e must not be blank" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
           END-IF
           EXIT.

       CF-VALIDATE-CLAUDE-CODE.
           MOVE 0 TO CF-FAIL
           IF CF-R-BILLINGLEN NOT = 12 OR
              CF-R-BILLING(1:12) NOT = "subscription" OR
              CF-R-BASELEN NOT = 25 OR
              CF-R-BASE(1:25) NOT = "https://api.anthropic.com"
              MOVE SPACES TO CF-ERR
              STRING
                "a route through claude_code re" DELIMITED BY SIZE
                "quires billing ""subscription" DELIMITED BY SIZE
                """ and base_url ""https://api." DELIMITED BY SIZE
                "anthropic.com""" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           IF CF-R-CLAUDELEN < 1 OR CF-R-CLAUDE(1:1) NOT = "/"
              MOVE SPACES TO CF-ERR
              STRING
                "route.claude_code must be an a" DELIMITED BY SIZE
                "bsolute path" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           IF CF-R-MODELLEN < 7 OR
              CF-R-MODEL(1:7) NOT = "claude-"
              MOVE SPACES TO CF-ERR
              STRING
                "a route through claude_code re" DELIMITED BY SIZE
                "quires the full name of a mode" DELIMITED BY SIZE
                "l, such as claude-opus-5-6" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           IF CF-R-CREDITS-PRESENT NOT = 1
              MOVE SPACES TO CF-ERR
              STRING
                "you haven't confirmed yet that" DELIMITED BY SIZE
                " extra usage is turned off; ru" DELIMITED BY SIZE
                "n skein config" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE CF-R-CREDITS(1:CF-R-CREDITSLEN)
             TO CF-DATE-STR(1:CF-R-CREDITSLEN)
           MOVE CF-R-CREDITSLEN TO CF-DATE-LEN
           PERFORM CF-DATE-VALID
           IF CF-DATE-OK NOT = 1
              MOVE SPACES TO CF-ERR
              STRING
                "you haven't confirmed yet that" DELIMITED BY SIZE
                " extra usage is turned off; ru" DELIMITED BY SIZE
                "n skein config" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO CF-REFUSES-EFFORTS
           PERFORM CF-VALIDATE-EFFORT
           IF CF-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING CF-I FROM 1 BY 1
              UNTIL CF-I > CF-R-EFFORTS-COUNT
              MOVE 0 TO CF-FLAG
              IF CF-R-EF-LEN(CF-I) = 3 AND
                 CF-R-EF-TEXT(CF-I)(1:3) = "low"
                 MOVE 1 TO CF-FLAG
              END-IF
              IF CF-R-EF-LEN(CF-I) = 6 AND
                 CF-R-EF-TEXT(CF-I)(1:6) = "medium"
                 MOVE 1 TO CF-FLAG
              END-IF
              IF CF-R-EF-LEN(CF-I) = 4 AND
                 CF-R-EF-TEXT(CF-I)(1:4) = "high"
                 MOVE 1 TO CF-FLAG
              END-IF
              IF CF-R-EF-LEN(CF-I) = 5 AND
                 CF-R-EF-TEXT(CF-I)(1:5) = "xhigh"
                 MOVE 1 TO CF-FLAG
              END-IF
              IF CF-R-EF-LEN(CF-I) = 3 AND
                 CF-R-EF-TEXT(CF-I)(1:3) = "max"
                 MOVE 1 TO CF-FLAG
              END-IF
              IF CF-FLAG = 0
                 MOVE SPACES TO CF-ERR
                 STRING
                   "route.efforts: Claude Code suppor" DELIMITED BY SIZE
                   "ts low, medium, high, xhigh, max," DELIMITED BY SIZE
                   " not """ DELIMITED BY SIZE
                   FUNCTION TRIM(CF-R-EF-TEXT(CF-I)) """"
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
                 EXIT PARAGRAPH
              END-IF
           END-PERFORM
           IF CF-R-CRED-PRESENT = 1
              MOVE SPACES TO CF-ERR
              STRING
                "route.credential_file does not" DELIMITED BY SIZE
                " apply to a route through clau" DELIMITED BY SIZE
                "de_code" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           PERFORM CF-REJECT-SUBSCRIPTION-SETTINGS
           EXIT.

       CF-VALIDATE-SUBSCRIPTION.
           MOVE 0 TO CF-FAIL
           IF NOT (CF-R-BASELEN >= 25 AND
              CF-R-BASE(1:25) = "https://api.openai.com/v1")
              PERFORM CF-IS-LOOPBACK
              IF CF-LOOPBACK NOT = 1
                 MOVE SPACES TO CF-ERR
                 STRING
                   "a subscription route must use " DELIMITED BY SIZE
                   "https://api.openai.com/v1" DELIMITED BY SIZE
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
                 EXIT PARAGRAPH
              END-IF
           END-IF
           IF CF-R-CRED-PRESENT NOT = 1
              MOVE SPACES TO CF-ERR
              STRING
                "a subscription route requires " DELIMITED BY SIZE
                "route.credential_file" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           IF CF-R-CREDITS-PRESENT NOT = 1
              MOVE SPACES TO CF-ERR
              STRING
                "you haven't confirmed yet that" DELIMITED BY SIZE
                " this subscription can't incur" DELIMITED BY SIZE
                " additional charges; run skein" DELIMITED BY SIZE
                " config" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE CF-R-CREDITS(1:CF-R-CREDITSLEN)
             TO CF-DATE-STR(1:CF-R-CREDITSLEN)
           MOVE CF-R-CREDITSLEN TO CF-DATE-LEN
           PERFORM CF-DATE-VALID
           IF CF-DATE-OK NOT = 1
              MOVE SPACES TO CF-ERR
              STRING
                "you haven't confirmed yet that" DELIMITED BY SIZE
                " this subscription can't incur" DELIMITED BY SIZE
                " additional charges; run skein" DELIMITED BY SIZE
                " config" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO CF-REFUSES-EFFORTS
           PERFORM CF-VALIDATE-EFFORT
           IF CF-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM CF-REJECT-SUBSCRIPTION-SETTINGS
           IF CF-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF CF-R-STREAM NOT = 1
              MOVE SPACES TO CF-ERR
              STRING
                "a subscription route requires " DELIMITED BY SIZE
                "route.stream: true" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
           END-IF
           EXIT.

       CF-REJECT-SUBSCRIPTION-SETTINGS.
           IF CF-R-MAXTOK-PRESENT = 1
              MOVE SPACES TO CF-ERR
              STRING
                "route.max_tokens does not appl" DELIMITED BY SIZE
                "y to a subscription route" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           IF CF-R-DISCACHE = 1
              MOVE SPACES TO CF-ERR
              STRING
                "route.disable_provider_cache d" DELIMITED BY SIZE
                "oes not apply to a subscriptio" DELIMITED BY SIZE
                "n route" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           IF CF-R-PROMPTCACHE = 1
              MOVE SPACES TO CF-ERR
              STRING
                "route.prompt_cache does not ap" DELIMITED BY SIZE
                "ply to a subscription route" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           IF CF-R-TIER-PRESENT = 1
              MOVE SPACES TO CF-ERR
              STRING
                "route.service_tier does not ap" DELIMITED BY SIZE
                "ply to a subscription route" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           IF CF-R-PROVONLY-COUNT > 0
              MOVE SPACES TO CF-ERR
              STRING
                "route.provider_only does not a" DELIMITED BY SIZE
                "pply to a subscription route" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           IF CF-R-EXPPROV-PRESENT = 1
              MOVE SPACES TO CF-ERR
              STRING
                "route.expected_response_provid" DELIMITED BY SIZE
                "er does not apply to a subscri" DELIMITED BY SIZE
                "ption route" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           IF CF-R-REQUEST-COUNT > 0
              MOVE SPACES TO CF-ERR
              STRING
                "route.request does not apply t" DELIMITED BY SIZE
                "o a subscription route" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
           END-IF
           EXIT.

       CF-VALIDATE-VIEW-CFG.
           MOVE 0 TO CF-FAIL
           IF CF-VIEW-READ-COUNT = 0
              MOVE SPACES TO CF-ERR
              STRING
                "view.read must contain at leas" DELIMITED BY SIZE
                "t one absolute path" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING CF-I FROM 1 BY 1
              UNTIL CF-I > CF-VIEW-READ-COUNT
              MOVE CF-VR-TEXT(CF-I) TO CF-STR2
              MOVE CF-VR-LEN(CF-I) TO CF-STR2LEN
              IF CF-STR2LEN < 1 OR CF-STR2(1:1) NOT = "/"
                 MOVE SPACES TO CF-ERR
                 STRING
                   "view.read must contain at leas" DELIMITED BY SIZE
                   "t one absolute path" DELIMITED BY SIZE
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
                 EXIT PARAGRAPH
              END-IF
           END-PERFORM
           IF CF-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING CF-I FROM 1 BY 1
              UNTIL CF-I > CF-VIEW-WRITE-COUNT
              MOVE CF-VW-TEXT(CF-I) TO CF-PATH-BUF
              MOVE CF-VW-LEN(CF-I) TO CF-PATH-LEN
              MOVE 0 TO CF-FLAG
              PERFORM VARYING CF-J FROM 1 BY 1
                 UNTIL CF-J > CF-VIEW-READ-COUNT
                 MOVE CF-VR-TEXT(CF-J) TO CF-STR2
                 MOVE CF-VR-LEN(CF-J) TO CF-STR2LEN
                 PERFORM CF-PATH-CONTAINS
                 IF CF-FLAG = 1
                    EXIT PERFORM
                 END-IF
              END-PERFORM
              IF CF-FLAG = 0
                 MOVE SPACES TO CF-ERR
                 STRING "view.write contains """
                   FUNCTION TRIM(CF-VW-TEXT(CF-I))
                   """, which is not inside a directory listed in "
                   "view.read" DELIMITED BY SIZE INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
                 EXIT PARAGRAPH
              END-IF
           END-PERFORM
           IF CF-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF CF-VIEW-TIMEOUT < 1 OR CF-VIEW-TIMEOUT > 600
              MOVE CF-VIEW-TIMEOUT TO CF-VAL
              PERFORM CF-FMT-NUMBER
              MOVE SPACES TO CF-ERR
              STRING "view.timeout_seconds out of bounds (1..=600): "
                FUNCTION TRIM(CF-FMT-S) DELIMITED BY SIZE INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           IF CF-VIEW-MAXOUT < 256 OR CF-VIEW-MAXOUT > 262144
              MOVE CF-VIEW-MAXOUT TO CF-VAL
              PERFORM CF-FMT-NUMBER
              MOVE SPACES TO CF-ERR
              STRING
                "view.max_output_bytes out of bounds " DELIMITED BY SIZE
                "(256..=262144): " DELIMITED BY SIZE
                FUNCTION TRIM(CF-FMT-S) DELIMITED BY SIZE INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           EXIT.

       CF-VALIDATE-LIMITS-CFG.
           IF CF-L-MAXREQ < 1 OR CF-L-MAXREQ > 200
              MOVE CF-L-MAXREQ TO CF-VAL
              PERFORM CF-FMT-NUMBER
              MOVE SPACES TO CF-ERR
              STRING "limits.max_requests out of bounds (1..=200): "
                FUNCTION TRIM(CF-FMT-S) DELIMITED BY SIZE INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           IF CF-L-MAXTOOL < 1 OR CF-L-MAXTOOL > 500
              MOVE CF-L-MAXTOOL TO CF-VAL
              PERFORM CF-FMT-NUMBER
              MOVE SPACES TO CF-ERR
              STRING "limits.max_tool_calls out of bounds (1..=500): "
                FUNCTION TRIM(CF-FMT-S) DELIMITED BY SIZE INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           IF CF-L-MAXWALL < 1 OR CF-L-MAXWALL > 28800
              MOVE CF-L-MAXWALL TO CF-VAL
              PERFORM CF-FMT-NUMBER
              MOVE SPACES TO CF-ERR
              STRING
                "limits.max_wall_seconds out of bound" DELIMITED BY SIZE
                "s (1..=28800): " DELIMITED BY SIZE
                FUNCTION TRIM(CF-FMT-S) DELIMITED BY SIZE INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           IF CF-L-MAXSUBREQ > 500
              MOVE CF-L-MAXSUBREQ TO CF-VAL
              PERFORM CF-FMT-NUMBER
              MOVE SPACES TO CF-ERR
              STRING
                "limits.max_subagent_requests out of " DELIMITED BY SIZE
                "bounds (0..=500): " DELIMITED BY SIZE
                FUNCTION TRIM(CF-FMT-S) DELIMITED BY SIZE INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           IF CF-L-MAXSEARCH > 500
              MOVE CF-L-MAXSEARCH TO CF-VAL
              PERFORM CF-FMT-NUMBER
              MOVE SPACES TO CF-ERR
              STRING "limits.max_searches out of bounds (0..=500): "
                FUNCTION TRIM(CF-FMT-S) DELIMITED BY SIZE INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           IF CF-L-MAXCONC < 1 OR CF-L-MAXCONC > 8
              MOVE CF-L-MAXCONC TO CF-VAL
              PERFORM CF-FMT-NUMBER
              MOVE SPACES TO CF-ERR
              STRING
                "limits.max_subagent_concurrency out " DELIMITED BY SIZE
                "of bounds (1..=8): " DELIMITED BY SIZE
                FUNCTION TRIM(CF-FMT-S) DELIMITED BY SIZE INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
           END-IF
           EXIT.

       CF-VALIDATE-PRICE.
           MOVE CF-PRICE-INUSD(1:CF-PRICE-INUSDLEN)
             TO CF-USD-TEXT(1:CF-PRICE-INUSDLEN)
           MOVE CF-PRICE-INUSDLEN TO CF-USD-TEXTLEN
           PERFORM CF-USD-PARSE
           IF CF-USD-OK NOT = 1
              MOVE SPACES TO CF-ERR
              STRING "route.price: " FUNCTION TRIM(CF-USD-ERR)
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE CF-PRICE-OUTUSD(1:CF-PRICE-OUTUSDLEN)
             TO CF-USD-TEXT(1:CF-PRICE-OUTUSDLEN)
           MOVE CF-PRICE-OUTUSDLEN TO CF-USD-TEXTLEN
           PERFORM CF-USD-PARSE
           IF CF-USD-OK NOT = 1
              MOVE SPACES TO CF-ERR
              STRING "route.price: " FUNCTION TRIM(CF-USD-ERR)
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           IF CF-PRICE-CACHED-PRESENT = 1
              MOVE CF-PRICE-CACHED(1:CF-PRICE-CACHEDLEN)
                TO CF-USD-TEXT(1:CF-PRICE-CACHEDLEN)
              MOVE CF-PRICE-CACHEDLEN TO CF-USD-TEXTLEN
              PERFORM CF-USD-PARSE
              IF CF-USD-OK NOT = 1
                 MOVE SPACES TO CF-ERR
                 STRING "route.price: " FUNCTION TRIM(CF-USD-ERR)
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
                 EXIT PARAGRAPH
              END-IF
           END-IF
           IF CF-PRICE-CACHEWRITE-PRESENT = 1
              MOVE CF-PRICE-CACHEWRITE(1:CF-PRICE-CACHEWRITELEN)
                TO CF-USD-TEXT(1:CF-PRICE-CACHEWRITELEN)
              MOVE CF-PRICE-CACHEWRITELEN TO CF-USD-TEXTLEN
              PERFORM CF-USD-PARSE
              IF CF-USD-OK NOT = 1
                 MOVE SPACES TO CF-ERR
                 STRING "route.price: " FUNCTION TRIM(CF-USD-ERR)
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
                 EXIT PARAGRAPH
              END-IF
           END-IF
           IF CF-PRICE-REQUSD-PRESENT = 1
              MOVE CF-PRICE-REQUSD(1:CF-PRICE-REQUSDLEN)
                TO CF-USD-TEXT(1:CF-PRICE-REQUSDLEN)
              MOVE CF-PRICE-REQUSDLEN TO CF-USD-TEXTLEN
              PERFORM CF-USD-PARSE
              IF CF-USD-OK NOT = 1
                 MOVE SPACES TO CF-ERR
                 STRING "route.price: " FUNCTION TRIM(CF-USD-ERR)
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
                 EXIT PARAGRAPH
              END-IF
           END-IF
           MOVE CF-PRICE-CHECKED(1:CF-PRICE-CHECKEDLEN)
             TO CF-DATE-STR(1:CF-PRICE-CHECKEDLEN)
           MOVE CF-PRICE-CHECKEDLEN TO CF-DATE-LEN
           PERFORM CF-DATE-VALID
           IF CF-DATE-OK NOT = 1
              MOVE SPACES TO CF-ERR
              STRING
                "route.price.checked_on must be" DELIMITED BY SIZE
                " a date (YYYY-MM-DD)" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
           END-IF
           EXIT.

       CF-VALIDATE-CONFIG.
           IF CF-R-CONTEXT-PRESENT = 1 AND CF-R-CONTEXT = 0
              MOVE SPACES TO CF-ERR
              STRING
                "route.context_tokens must be p" DELIMITED BY SIZE
                "ositive" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           IF CF-R-SHORTEN-PRESENT = 1
              IF CF-R-SHORTEN < 1000 OR
                 (CF-R-CONTEXT-PRESENT = 1 AND
                  CF-R-SHORTEN > CF-R-CONTEXT)
                 MOVE SPACES TO CF-ERR
                 STRING
                   "route.shorten_at must be at le" DELIMITED BY SIZE
                   "ast 1000 and at most route.con" DELIMITED BY SIZE
                   "text_tokens" DELIMITED BY SIZE
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
                 EXIT PARAGRAPH
              END-IF
           END-IF
           IF CF-R-PRICE-PRESENT = 1
              IF CF-R-BILLINGLEN NOT = 7 OR
                 CF-R-BILLING(1:7) NOT = "metered"
                 MOVE SPACES TO CF-ERR
                 STRING
                   "route.price requires a metered" DELIMITED BY SIZE
                   " route" DELIMITED BY SIZE
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
                 EXIT PARAGRAPH
              END-IF
              PERFORM CF-VALIDATE-PRICE
              IF CF-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
           END-IF
           IF CF-STOPCFG-PRESENT = 1
              MOVE CF-STOPCFG-WARN(1:CF-STOPCFG-WARNLEN)
                TO CF-USD-TEXT(1:CF-STOPCFG-WARNLEN)
              MOVE CF-STOPCFG-WARNLEN TO CF-USD-TEXTLEN
              PERFORM CF-USD-PARSE
              IF CF-USD-OK NOT = 1
                 MOVE CF-USD-ERR TO CF-ERR
                 MOVE 1 TO CF-FAIL
                 EXIT PARAGRAPH
              END-IF
              MOVE CF-PICOS TO CF-WARN-PICOS
              MOVE CF-STOPCFG-STOPUSD(1:CF-STOPCFG-STOPUSDUSDLEN)
                TO CF-USD-TEXT(1:CF-STOPCFG-STOPUSDUSDLEN)
              MOVE CF-STOPCFG-STOPUSDUSDLEN TO CF-USD-TEXTLEN
              PERFORM CF-USD-PARSE
              IF CF-USD-OK NOT = 1
                 MOVE CF-USD-ERR TO CF-ERR
                 MOVE 1 TO CF-FAIL
                 EXIT PARAGRAPH
              END-IF
              MOVE CF-PICOS TO CF-STOPCFG-PICOS
              IF CF-STOPCFG-PICOS = 0 OR
                 CF-WARN-PICOS > CF-STOPCFG-PICOS
                 MOVE SPACES TO CF-ERR
                 STRING
                   "stop.stop_usd must be positive" DELIMITED BY SIZE
                   " and at least as high as stop." DELIMITED BY SIZE
                   "warn_usd" DELIMITED BY SIZE
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
                 EXIT PARAGRAPH
              END-IF
              PERFORM CF-IS-LOOPBACK
              IF NOT (CF-R-BILLINGLEN = 7 AND
                 CF-R-BILLING(1:7) = "metered" AND
                 CF-LOOPBACK = 0)
                 MOVE SPACES TO CF-ERR
                 STRING
                   "stop applies only to metered r" DELIMITED BY SIZE
                   "outes; use limits instead" DELIMITED BY SIZE
                   INTO CF-ERR
                 END-STRING
                 MOVE 1 TO CF-FAIL
                 EXIT PARAGRAPH
              END-IF
           END-IF
           EXIT.

       CF-FMT-NUMBER.
           MOVE CF-VAL TO CF-FMT-D
           MOVE CF-FMT-D TO CF-FMT-X
           MOVE SPACES TO CF-FMT-S
           MOVE 0 TO CF-FMT-SLEN
           PERFORM VARYING CF-J FROM 1 BY 1 UNTIL CF-J > 18
              IF CF-FMT-SLEN = 0
                 IF CF-FMT-X(CF-J:1) NOT = SPACE
                    ADD 1 TO CF-FMT-SLEN
                    MOVE CF-FMT-X(CF-J:1) TO CF-FMT-S(CF-FMT-SLEN:1)
                 END-IF
              ELSE
                 ADD 1 TO CF-FMT-SLEN
                 MOVE CF-FMT-X(CF-J:1) TO CF-FMT-S(CF-FMT-SLEN:1)
              END-IF
           END-PERFORM
           EXIT.

       CF-OUT-RESET.
           MOVE 0 TO CF-OUTLEN
           MOVE SPACES TO CF-OUT
           EXIT.

       CF-OUT-LIT.
           MOVE 0 TO CF-TMPLEN
           PERFORM VARYING CF-J FROM 1024 BY -1 UNTIL CF-J < 1 OR
              CF-TMP(CF-J:1) NOT = SPACE
              CONTINUE
           END-PERFORM
           MOVE CF-J TO CF-TMPLEN
           IF CF-OUTLEN + CF-TMPLEN > CF-OUTMAX
              MOVE SPACES TO CF-ERR
              STRING
                "resource_limit: canonical JSON" DELIMITED BY SIZE
                " too large" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           IF CF-TMPLEN > 0
              MOVE CF-TMP(1:CF-TMPLEN)
                TO CF-OUT(CF-OUTLEN + 1:CF-TMPLEN)
              ADD CF-TMPLEN TO CF-OUTLEN
           END-IF
           EXIT.

       CF-OUT-STR.
           CALL "JSON-ESCAPE" USING CF-STR CF-STRLEN CF-ESC
             CF-OUTMAX CF-ESCLEN CF-JERR
           IF CF-JERR NOT = SPACES
              MOVE SPACES TO CF-ERR
              STRING
                "resource_limit: canonical JSON" DELIMITED BY SIZE
                " too large" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           IF CF-OUTLEN + CF-ESCLEN + 2 > CF-OUTMAX
              MOVE SPACES TO CF-ERR
              STRING
                "resource_limit: canonical JSON" DELIMITED BY SIZE
                " too large" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE '"' TO CF-OUT(CF-OUTLEN + 1:1)
           ADD 1 TO CF-OUTLEN
           IF CF-ESCLEN > 0
              MOVE CF-ESC(1:CF-ESCLEN)
                TO CF-OUT(CF-OUTLEN + 1:CF-ESCLEN)
              ADD CF-ESCLEN TO CF-OUTLEN
           END-IF
           MOVE '"' TO CF-OUT(CF-OUTLEN + 1:1)
           ADD 1 TO CF-OUTLEN
           EXIT.

       CF-OUT-STR2.
           MOVE CF-STR2 TO CF-STR
           MOVE CF-STR2LEN TO CF-STRLEN
           PERFORM CF-OUT-STR
           EXIT.

       CF-OUT-INT.
           MOVE CF-VAL TO CF-FMT-D
           MOVE CF-FMT-D TO CF-FMT-X
           MOVE SPACES TO CF-TMP
           MOVE 0 TO CF-TMPLEN
           PERFORM VARYING CF-J FROM 1 BY 1 UNTIL CF-J > 18
              IF CF-TMPLEN = 0
                 IF CF-FMT-X(CF-J:1) NOT = SPACE
                    ADD 1 TO CF-TMPLEN
                    MOVE CF-FMT-X(CF-J:1)
                      TO CF-TMP(CF-TMPLEN:1)
                 END-IF
              ELSE
                 ADD 1 TO CF-TMPLEN
                 MOVE CF-FMT-X(CF-J:1)
                   TO CF-TMP(CF-TMPLEN:1)
              END-IF
           END-PERFORM
           IF CF-TMPLEN = 0
              MOVE "0" TO CF-TMP
              MOVE 1 TO CF-TMPLEN
           END-IF
           PERFORM CF-OUT-LIT
           EXIT.

       CF-OUT-BOOL.
           IF CF-VAL = 1
              MOVE "true" TO CF-TMP
           ELSE
              MOVE "false" TO CF-TMP
           END-IF
           PERFORM CF-OUT-LIT
           EXIT.

       CF-OUT-RAW-NODE.
           CALL "JSON-RAW" USING CF-NODE2 CF-RAW CF-OUTMAX
             CF-RAWLEN CF-JERR
           IF CF-JERR NOT = SPACES
              MOVE SPACES TO CF-ERR
              STRING
                "resource_limit: canonical JSON" DELIMITED BY SIZE
                " too large" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           IF CF-OUTLEN + CF-RAWLEN > CF-OUTMAX
              MOVE SPACES TO CF-ERR
              STRING
                "resource_limit: canonical JSON" DELIMITED BY SIZE
                " too large" DELIMITED BY SIZE
                INTO CF-ERR
              END-STRING
              MOVE 1 TO CF-FAIL
              EXIT PARAGRAPH
           END-IF
           IF CF-RAWLEN > 0
              MOVE CF-RAW(1:CF-RAWLEN)
                TO CF-OUT(CF-OUTLEN + 1:CF-RAWLEN)
              ADD CF-RAWLEN TO CF-OUTLEN
           END-IF
           EXIT.

       CF-BUILD-ROUTE-JSON.
           MOVE "{" TO CF-TMP
           PERFORM CF-OUT-LIT
           MOVE '"base_url":' TO CF-TMP
           PERFORM CF-OUT-LIT
           MOVE CF-R-BASE(1:CF-R-BASELEN) TO CF-STR(1:CF-R-BASELEN)
           MOVE CF-R-BASELEN TO CF-STRLEN
           PERFORM CF-OUT-STR
           MOVE ',"model":' TO CF-TMP
           PERFORM CF-OUT-LIT
           MOVE CF-R-MODEL(1:CF-R-MODELLEN) TO CF-STR(1:CF-R-MODELLEN)
           MOVE CF-R-MODELLEN TO CF-STRLEN
           PERFORM CF-OUT-STR
           MOVE ',"billing":' TO CF-TMP
           PERFORM CF-OUT-LIT
           MOVE CF-R-BILLING(1:CF-R-BILLINGLEN)
             TO CF-STR(1:CF-R-BILLINGLEN)
           MOVE CF-R-BILLINGLEN TO CF-STRLEN
           PERFORM CF-OUT-STR
           PERFORM CF-BUILD-ROUTE-JSON-OPTIONAL
           IF CF-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE ',"provider_only":[' TO CF-TMP
           PERFORM CF-OUT-LIT
           PERFORM VARYING CF-I FROM 1 BY 1
              UNTIL CF-I > CF-R-PROVONLY-COUNT
              IF CF-I > 1
                 MOVE "," TO CF-TMP
                 PERFORM CF-OUT-LIT
              END-IF
              MOVE CF-R-PO-TEXT(CF-I) TO CF-STR
              MOVE CF-R-PO-LEN(CF-I) TO CF-STRLEN
              PERFORM CF-OUT-STR
           END-PERFORM
           MOVE '],"expected_response_provider":' TO CF-TMP
           PERFORM CF-OUT-LIT
           IF CF-R-EXPPROV-PRESENT = 1
              MOVE CF-R-EXPPROV(1:CF-R-EXPPROVLEN)
                TO CF-STR(1:CF-R-EXPPROVLEN)
              MOVE CF-R-EXPPROVLEN TO CF-STRLEN
              PERFORM CF-OUT-STR
           ELSE
              MOVE "null" TO CF-TMP
              PERFORM CF-OUT-LIT
           END-IF
           MOVE ',"credential_file":' TO CF-TMP
           PERFORM CF-OUT-LIT
           IF CF-R-CRED-PRESENT = 1
              MOVE CF-R-CRED(1:CF-R-CREDLEN) TO CF-STR(1:CF-R-CREDLEN)
              MOVE CF-R-CREDLEN TO CF-STRLEN
              PERFORM CF-OUT-STR
           ELSE
              MOVE "null" TO CF-TMP
              PERFORM CF-OUT-LIT
           END-IF
           MOVE ',"credits_blocked_on":' TO CF-TMP
           PERFORM CF-OUT-LIT
           IF CF-R-CREDITS-PRESENT = 1
              MOVE CF-R-CREDITS(1:CF-R-CREDITSLEN)
                TO CF-STR(1:CF-R-CREDITSLEN)
              MOVE CF-R-CREDITSLEN TO CF-STRLEN
              PERFORM CF-OUT-STR
           ELSE
              MOVE "null" TO CF-TMP
              PERFORM CF-OUT-LIT
           END-IF
           MOVE ',"reasoning_effort":' TO CF-TMP
           PERFORM CF-OUT-LIT
           IF CF-R-EFFORT-PRESENT = 1
              MOVE CF-R-EFFORT(1:CF-R-EFFORTLEN)
                TO CF-STR(1:CF-R-EFFORTLEN)
              MOVE CF-R-EFFORTLEN TO CF-STRLEN
              PERFORM CF-OUT-STR
           ELSE
              MOVE "null" TO CF-TMP
              PERFORM CF-OUT-LIT
           END-IF
           MOVE ',"efforts":[' TO CF-TMP
           PERFORM CF-OUT-LIT
           PERFORM VARYING CF-I FROM 1 BY 1
              UNTIL CF-I > CF-R-EFFORTS-COUNT
              IF CF-I > 1
                 MOVE "," TO CF-TMP
                 PERFORM CF-OUT-LIT
              END-IF
              MOVE CF-R-EF-TEXT(CF-I) TO CF-STR
              MOVE CF-R-EF-LEN(CF-I) TO CF-STRLEN
              PERFORM CF-OUT-STR
           END-PERFORM
           MOVE '],"service_tier":' TO CF-TMP
           PERFORM CF-OUT-LIT
           IF CF-R-TIER-PRESENT = 1
              MOVE CF-R-TIER(1:CF-R-TIERLEN) TO CF-STR(1:CF-R-TIERLEN)
              MOVE CF-R-TIERLEN TO CF-STRLEN
              PERFORM CF-OUT-STR
           ELSE
              MOVE "null" TO CF-TMP
              PERFORM CF-OUT-LIT
           END-IF
           MOVE ',"max_tokens":' TO CF-TMP
           PERFORM CF-OUT-LIT
           IF CF-R-MAXTOK-PRESENT = 1
              MOVE CF-R-MAXTOK TO CF-VAL
              PERFORM CF-OUT-INT
           ELSE
              MOVE "null" TO CF-TMP
              PERFORM CF-OUT-LIT
           END-IF
           MOVE ',"stream":' TO CF-TMP
           PERFORM CF-OUT-LIT
           MOVE CF-R-STREAM TO CF-VAL
           PERFORM CF-OUT-BOOL
           MOVE ',"disable_provider_cache":' TO CF-TMP
           PERFORM CF-OUT-LIT
           MOVE CF-R-DISCACHE TO CF-VAL
           PERFORM CF-OUT-BOOL
           MOVE ',"prompt_cache":' TO CF-TMP
           PERFORM CF-OUT-LIT
           MOVE CF-R-PROMPTCACHE TO CF-VAL
           PERFORM CF-OUT-BOOL
           MOVE ',"request":' TO CF-TMP
           PERFORM CF-OUT-LIT
           IF CF-R-REQUEST-PRESENT = 1
              MOVE CF-R-REQUEST-NODE TO CF-NODE2
              PERFORM CF-OUT-RAW-NODE
           ELSE
              MOVE "{}" TO CF-TMP
              PERFORM CF-OUT-LIT
           END-IF
           MOVE ',"timeout_seconds":' TO CF-TMP
           PERFORM CF-OUT-LIT
           MOVE CF-R-TIMEOUT TO CF-VAL
           PERFORM CF-OUT-INT
           MOVE ',"context_tokens":' TO CF-TMP
           PERFORM CF-OUT-LIT
           IF CF-R-CONTEXT-PRESENT = 1
              MOVE CF-R-CONTEXT TO CF-VAL
              PERFORM CF-OUT-INT
           ELSE
              MOVE "null" TO CF-TMP
              PERFORM CF-OUT-LIT
           END-IF
           MOVE ',"shorten_at":' TO CF-TMP
           PERFORM CF-OUT-LIT
           IF CF-R-SHORTEN-PRESENT = 1
              MOVE CF-R-SHORTEN TO CF-VAL
              PERFORM CF-OUT-INT
           ELSE
              MOVE "null" TO CF-TMP
              PERFORM CF-OUT-LIT
           END-IF
           MOVE ',"good_for":' TO CF-TMP
           PERFORM CF-OUT-LIT
           IF CF-R-GOODFOR-PRESENT = 1
              MOVE CF-R-GOODFOR(1:CF-R-GOODFORLEN)
                TO CF-STR(1:CF-R-GOODFORLEN)
              MOVE CF-R-GOODFORLEN TO CF-STRLEN
              PERFORM CF-OUT-STR
           ELSE
              MOVE "null" TO CF-TMP
              PERFORM CF-OUT-LIT
           END-IF
           MOVE ',"price":' TO CF-TMP
           PERFORM CF-OUT-LIT
           IF CF-R-PRICE-PRESENT = 1
              MOVE CF-R-PRICE-NODE TO CF-NODE2
              PERFORM CF-OUT-RAW-NODE
           ELSE
              MOVE "null" TO CF-TMP
              PERFORM CF-OUT-LIT
           END-IF
           MOVE "}" TO CF-TMP
           PERFORM CF-OUT-LIT
           EXIT.

       CF-BUILD-ROUTE-JSON-OPTIONAL.
           MOVE ',"claude_code":' TO CF-TMP
           PERFORM CF-OUT-LIT
           IF CF-R-CLAUDE-PRESENT = 1
              MOVE CF-R-CLAUDE(1:CF-R-CLAUDELEN)
                TO CF-STR(1:CF-R-CLAUDELEN)
              MOVE CF-R-CLAUDELEN TO CF-STRLEN
              PERFORM CF-OUT-STR
           ELSE
              MOVE "null" TO CF-TMP
              PERFORM CF-OUT-LIT
           END-IF
           MOVE ',"expected_response_model":' TO CF-TMP
           PERFORM CF-OUT-LIT
           IF CF-R-EXPMODEL-PRESENT = 1
              MOVE CF-R-EXPMODEL(1:CF-R-EXPMODELLEN)
                TO CF-STR(1:CF-R-EXPMODELLEN)
              MOVE CF-R-EXPMODELLEN TO CF-STRLEN
              PERFORM CF-OUT-STR
           ELSE
              MOVE "null" TO CF-TMP
              PERFORM CF-OUT-LIT
           END-IF
           EXIT.

       CF-BUILD-CANONICAL.
           PERFORM CF-OUT-RESET
           MOVE "{" TO CF-TMP
           PERFORM CF-OUT-LIT
           MOVE '"route":' TO CF-TMP
           PERFORM CF-OUT-LIT
           PERFORM CF-BUILD-ROUTE-JSON
           IF CF-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE ',"system_prompt":' TO CF-TMP
           PERFORM CF-OUT-LIT
           IF CF-SYSTEM-PRESENT = 1
              MOVE CF-SYSTEM(1:CF-SYSTEMLEN) TO CF-STR(1:CF-SYSTEMLEN)
              MOVE CF-SYSTEMLEN TO CF-STRLEN
              PERFORM CF-OUT-STR
           ELSE
              MOVE "null" TO CF-TMP
              PERFORM CF-OUT-LIT
           END-IF
           MOVE ',"authority":{"allow_dispatch":' TO CF-TMP
           PERFORM CF-OUT-LIT
           MOVE CF-AUTH-ALLOW TO CF-VAL
           PERFORM CF-OUT-BOOL
           MOVE '},"view":' TO CF-TMP
           PERFORM CF-OUT-LIT
           IF CF-VIEW-PRESENT = 1
              PERFORM CF-OUT-VIEW
           ELSE
              MOVE "null" TO CF-TMP
              PERFORM CF-OUT-LIT
           END-IF
           MOVE ',"limits":' TO CF-TMP
           PERFORM CF-OUT-LIT
           IF CF-LIMITS-PRESENT = 1
              PERFORM CF-OUT-LIMITS
           ELSE
              MOVE "null" TO CF-TMP
              PERFORM CF-OUT-LIT
           END-IF
           MOVE ',"stop":' TO CF-TMP
           PERFORM CF-OUT-LIT
           IF CF-STOPCFG-PRESENT = 1
              MOVE '{"warn_usd":' TO CF-TMP
              PERFORM CF-OUT-LIT
              MOVE CF-STOPCFG-WARN(1:CF-STOPCFG-WARNLEN)
                TO CF-STR(1:CF-STOPCFG-WARNLEN)
              MOVE CF-STOPCFG-WARNLEN TO CF-STRLEN
              PERFORM CF-OUT-STR
              MOVE ',"stop_usd":' TO CF-TMP
              PERFORM CF-OUT-LIT
              MOVE CF-STOPCFG-STOPUSD(1:CF-STOPCFG-STOPUSDUSDLEN)
                TO CF-STR(1:CF-STOPCFG-STOPUSDUSDLEN)
              MOVE CF-STOPCFG-STOPUSDUSDLEN TO CF-STRLEN
              PERFORM CF-OUT-STR
              MOVE "}" TO CF-TMP
              PERFORM CF-OUT-LIT
           ELSE
              MOVE "null" TO CF-TMP
              PERFORM CF-OUT-LIT
           END-IF
           MOVE "}" TO CF-TMP
           PERFORM CF-OUT-LIT
           EXIT.

       CF-OUT-VIEW.
           MOVE '{"read":[' TO CF-TMP
           PERFORM CF-OUT-LIT
           PERFORM VARYING CF-I FROM 1 BY 1
              UNTIL CF-I > CF-VIEW-READ-COUNT
              IF CF-I > 1
                 MOVE "," TO CF-TMP
                 PERFORM CF-OUT-LIT
              END-IF
              MOVE CF-VR-TEXT(CF-I) TO CF-STR
              MOVE CF-VR-LEN(CF-I) TO CF-STRLEN
              PERFORM CF-OUT-STR
           END-PERFORM
           MOVE '],"write":[' TO CF-TMP
           PERFORM CF-OUT-LIT
           PERFORM VARYING CF-I FROM 1 BY 1
              UNTIL CF-I > CF-VIEW-WRITE-COUNT
              IF CF-I > 1
                 MOVE "," TO CF-TMP
                 PERFORM CF-OUT-LIT
              END-IF
              MOVE CF-VW-TEXT(CF-I) TO CF-STR
              MOVE CF-VW-LEN(CF-I) TO CF-STRLEN
              PERFORM CF-OUT-STR
           END-PERFORM
           MOVE '],"timeout_seconds":' TO CF-TMP
           PERFORM CF-OUT-LIT
           MOVE CF-VIEW-TIMEOUT TO CF-VAL
           PERFORM CF-OUT-INT
           MOVE ',"max_output_bytes":' TO CF-TMP
           PERFORM CF-OUT-LIT
           MOVE CF-VIEW-MAXOUT TO CF-VAL
           PERFORM CF-OUT-INT
           MOVE "}" TO CF-TMP
           PERFORM CF-OUT-LIT
           EXIT.

       CF-OUT-LIMITS.
           MOVE '{"max_requests":' TO CF-TMP
           PERFORM CF-OUT-LIT
           MOVE CF-L-MAXREQ TO CF-VAL
           PERFORM CF-OUT-INT
           MOVE ',"max_tool_calls":' TO CF-TMP
           PERFORM CF-OUT-LIT
           MOVE CF-L-MAXTOOL TO CF-VAL
           PERFORM CF-OUT-INT
           MOVE ',"max_wall_seconds":' TO CF-TMP
           PERFORM CF-OUT-LIT
           MOVE CF-L-MAXWALL TO CF-VAL
           PERFORM CF-OUT-INT
           MOVE ',"max_subagent_requests":' TO CF-TMP
           PERFORM CF-OUT-LIT
           MOVE CF-L-MAXSUBREQ TO CF-VAL
           PERFORM CF-OUT-INT
           MOVE ',"max_searches":' TO CF-TMP
           PERFORM CF-OUT-LIT
           MOVE CF-L-MAXSEARCH TO CF-VAL
           PERFORM CF-OUT-INT
           MOVE ',"max_subagent_concurrency":' TO CF-TMP
           PERFORM CF-OUT-LIT
           MOVE CF-L-MAXCONC TO CF-VAL
           PERFORM CF-OUT-INT
           MOVE "}" TO CF-TMP
           PERFORM CF-OUT-LIT
           EXIT.
