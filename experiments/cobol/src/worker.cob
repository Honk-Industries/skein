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
       01 WK-R-CONTEXT-PRESENT PIC S9(4) COMP-5.
       01 WK-R-CONTEXT PIC S9(18) COMP-5.
       01 WK-R-SHORTEN-PRESENT PIC S9(4) COMP-5.
       01 WK-R-SHORTEN PIC S9(18) COMP-5.
       01 WK-TIMEOUT PIC S9(18) COMP-5.
       01 WK-HELPERS-DIR PIC X(4096).
       01 WK-HELPERS-DIRLEN PIC S9(9) COMP-5.
       01 WK-THREAD-DIR PIC X(4096).
       01 WK-THREAD-DIRLEN PIC S9(9) COMP-5.
       01 WK-JOURNAL-PATH PIC X(4096).
       01 WK-JOURNAL-PATHLEN PIC S9(9) COMP-5.
       01 WK-DIRMODE PIC S9(9) COMP-5 VALUE 448.
       01 WK-EXISTS PIC S9(9) COMP-5.
       01 WK-LOCK-PATH PIC X(4096).
       01 WK-LOCK-PATHLEN PIC S9(9) COMP-5.
       01 WK-LOCK-FD PIC S9(9) COMP-5 VALUE -1.
       01 WK-LOCK-ERR PIC S9(9) COMP-5.
       01 WK-LOCK-RC PIC S9(9) COMP-5.
       01 WK-PID PIC S9(9) COMP-5.
       01 WK-PPID PIC S9(9) COMP-5.
       01 WK-EFF-TIMEOUT PIC S9(18) COMP-5.
       01 WK-CACHED-PRESENT PIC S9(4) COMP-5.
       01 WK-CACHED-VAL PIC S9(18) COMP-5.
       01 WK-REASONING-PRESENT PIC S9(4) COMP-5.
       01 WK-REASONING-VAL PIC S9(18) COMP-5.
       01 WK-CONT-FLAG PIC S9(4) COMP-5.
       01 WK-CONT-TERMS-FOUND PIC S9(4) COMP-5.
       01 WK-CONT-ROLE PIC X(256).
       01 WK-CONT-ROLELEN PIC S9(9) COMP-5.
       01 WK-CONT-FOLDER PIC X(4096).
       01 WK-CONT-FOLDERLEN PIC S9(9) COMP-5.
       01 WK-CONT-SYSTEM PIC X(1048576).
       01 WK-CONT-SYSTEMLEN PIC S9(9) COMP-5.
       01 WK-CONT-SYSTEM-PRESENT PIC S9(4) COMP-5.
       01 WK-CONT-READ-COUNT PIC S9(9) COMP-5.
       01 WK-CONT-WRITE-COUNT PIC S9(9) COMP-5.
       01 WK-CONT-R-NAME PIC X(1024).
       01 WK-CONT-R-NAMELEN PIC S9(9) COMP-5.
       01 WK-CONT-R-URL PIC X(1024).
       01 WK-CONT-R-URLLEN PIC S9(9) COMP-5.
       01 WK-CONT-R-MODEL PIC X(512).
       01 WK-CONT-R-MODELLEN PIC S9(9) COMP-5.
       01 WK-CONT-R-BILLING PIC X(32).
       01 WK-CONT-R-BILLINGLEN PIC S9(9) COMP-5.
       01 WK-CONT-R-EFFORT PIC X(256).
       01 WK-CONT-R-EFFORTLEN PIC S9(9) COMP-5.
       01 WK-CONT-R-EFFORT-PRESENT PIC S9(4) COMP-5.
       01 WK-CONT-R-STREAM PIC S9(4) COMP-5.
       01 WK-CONT-R-OTHER PIC S9(4) COMP-5.
       01 WK-EFF-CHANGES PIC S9(4) COMP-5.
       01 WK-REC-IDX PIC S9(9) COMP-5.
       01 WK-REC-KIND PIC S9(4) COMP-5.
       01 WK-RECPAYLOADMAX PIC S9(9) COMP-5 VALUE 4194304.
       01 WK-PV-READ-COUNT PIC S9(9) COMP-5.
       01 WK-PV-READS.
          05 WK-PV-READ OCCURS 32.
             10 WK-PV-READ-TEXT PIC X(4096).
             10 WK-PV-READ-LEN PIC S9(9) COMP-5.
       01 WK-PV-WRITE-COUNT PIC S9(9) COMP-5.
       01 WK-PV-WRITES.
          05 WK-PV-WRITE OCCURS 32.
             10 WK-PV-WRITE-TEXT PIC X(4096).
             10 WK-PV-WRITE-LEN PIC S9(9) COMP-5.
       01 WK-CR-READ-COUNT PIC S9(9) COMP-5.
       01 WK-CR-READS.
          05 WK-CR-READ OCCURS 32.
             10 WK-CR-READ-TEXT PIC X(4096).
             10 WK-CR-READ-LEN PIC S9(9) COMP-5.
       01 WK-CR-WRITE-COUNT PIC S9(9) COMP-5.
       01 WK-CR-WRITES.
          05 WK-CR-WRITE OCCURS 32.
             10 WK-CR-WRITE-TEXT PIC X(4096).
             10 WK-CR-WRITE-LEN PIC S9(9) COMP-5.
       01 WK-PV-TIMEOUT-S PIC S9(9) COMP-5.
       01 WK-PV-MAXOUT PIC S9(9) COMP-5.
       01 WK-COV-A PIC X(4096).
       01 WK-COV-ALEN PIC S9(9) COMP-5.
       01 WK-COV-B PIC X(4096).
       01 WK-COV-BLEN PIC S9(9) COMP-5.
       01 WK-COVERED PIC S9(4) COMP-5.
       01 WK-THREAD-ID PIC X(32).
       01 WK-WALL-MS PIC S9(18) COMP-5.
       01 WK-NOW-BEGIN PIC S9(18) COMP-5.
       01 WK-NOW-END PIC S9(18) COMP-5.
       01 WK-DURATION PIC S9(18) COMP-5.
       01 WK-MID PIC X(128).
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
       01 WK-CONFIG PIC X(4096).
       01 WK-CONFIGLEN PIC S9(9) COMP-5.
       01 WK-HOME PIC X(4096).
       01 WK-HOMELEN PIC S9(9) COMP-5.
       01 WK-LEAD-ROLE PIC X(256).
       01 WK-LEAD-ROLELEN PIC S9(9) COMP-5.
       01 WK-JOB-REQUESTS PIC S9(9) COMP-5.
       01 WK-JOB-TOOLCALLS PIC S9(9) COMP-5.
       01 WK-JOB-TOOLCALLS-PRESENT PIC S9(4) COMP-5.
       01 WK-JOB-SECONDS PIC S9(9) COMP-5.
       01 WK-JOB-PID PIC S9(9) COMP-5 VALUE 1.
       01 WK-CHANGES PIC S9(4) COMP-5.
       01 WK-BY-USER PIC S9(4) COMP-5.
       01 WK-ROUTE-EXPLICIT PIC S9(4) COMP-5.
       01 WK-BOOL-VAL PIC S9(4) COMP-5.
       01 WK-BOOL-PRESENT PIC S9(4) COMP-5.
       01 WK-RP-ERR PIC X(512).
       01 WK-VIEW PIC X(4194304).
       01 WK-VIEWLEN PIC S9(9) COMP-5.
       01 WK-VIEWMAX PIC S9(9) COMP-5 VALUE 1048576.
       01 WK-SYSTEMMAX PIC S9(9) COMP-5 VALUE 1048576.
       01 WK-WITH-TOOLS PIC S9(4) COMP-5.
       01 WK-VIEW-TIMEOUT-S PIC S9(9) COMP-5.
       01 WK-READS-JSON PIC X(1048576).
       01 WK-READS-JSONLEN PIC S9(9) COMP-5.
       01 WK-WRITES-JSON PIC X(1048576).
       01 WK-WRITES-JSONLEN PIC S9(9) COMP-5.
       01 WK-WRITES-PRESENT PIC S9(4) COMP-5.
       01 WK-EFF-SYSTEM PIC X(1048576).
       01 WK-EFF-SYSTEMLEN PIC S9(9) COMP-5.
       01 WK-EFF-SYSTEM-PRESENT PIC S9(4) COMP-5.
       01 WK-MAX-REQUESTS PIC S9(9) COMP-5.
       01 WK-MAX-TOOLCALLS PIC S9(9) COMP-5.
       01 WK-MAX-WALL-S PIC S9(9) COMP-5.
       01 WK-SCHEMA PIC X(1048576).
       01 WK-SCHEMALEN PIC S9(9) COMP-5.
       01 WK-SCHEMAMAX PIC S9(9) COMP-5 VALUE 1048576.
       01 WK-HISTORY PIC X(4194304).
       01 WK-HISTORYLEN PIC S9(9) COMP-5.
       01 WK-HISTORYMAX PIC S9(9) COMP-5 VALUE 4194304.
       01 WK-HIST-ERR PIC X(512).
       01 WK-PARAMS PIC X(1048576).
       01 WK-PARAMSLEN PIC S9(9) COMP-5.
       01 WK-APPEND-CTX PIC X(8) VALUE "JOURNAL".
       01 WK-DRY-RUN-FLAG PIC S9(4) COMP-5.
       01 WK-REQUESTS-USED PIC S9(9) COMP-5.
       01 WK-TOOLCALLS-USED PIC S9(9) COMP-5.
       01 WK-START-MS PIC S9(18) COMP-5.
       01 WK-NOW-MS PIC S9(18) COMP-5.
       01 WK-ELAPSED-MS PIC S9(18) COMP-5.
       01 WK-WALL-LIMIT-MS PIC S9(18) COMP-5.
       01 WK-REMAIN-MS PIC S9(18) COMP-5.
       01 WK-RESERVE-MS PIC S9(18) COMP-5.
       01 WK-TOOL-WALL-MS PIC S9(18) COMP-5.
       01 WK-MODEL-ID PIC X(64).
       01 WK-MODEL-IDLEN PIC S9(9) COMP-5.
       01 WK-TOOL-ID PIC X(64).
       01 WK-TOOL-IDLEN PIC S9(9) COMP-5.
       01 WK-LOOP-DONE PIC S9(4) COMP-5.
       01 WK-CANCEL-VAL PIC S9(4) COMP-5.
       01 WK-NEG-ONE PIC S9(9) COMP-5.
       01 WK-TAILCODE PIC S9(4) COMP-5.
       01 WK-TAILOFF PIC S9(18) COMP-5.
       01 WK-TAILDETAIL PIC X(512).
       01 WK-REC-COUNT PIC S9(9) COMP-5.
       01 WK-CRED PIC X(4096).
       01 WK-CREDLEN PIC S9(9) COMP-5.
       01 WK-RESP-PROVIDER PIC X(1024).
       01 WK-RESP-PROVIDERMAX PIC S9(9) COMP-5 VALUE 1024.
       01 WK-RESP-PROVIDERLEN PIC S9(9) COMP-5.
       01 WK-RESP-PROVIDER-PRESENT PIC S9(4) COMP-5.
       01 WK-END-WHY PIC X(16).
       01 WK-END-DETAIL PIC X(1024).
       01 WK-END-DETAILLEN PIC S9(9) COMP-5.
       01 WK-STRPTR PIC S9(9) COMP-5.
       01 WK-TC-COUNT PIC S9(9) COMP-5.
       01 WK-TC-IDX PIC S9(9) COMP-5.
       01 WK-TC-MAX PIC S9(9) COMP-5 VALUE 1024.
       01 WK-TC-POOL PIC X(2097152).
       01 WK-TC-POOLMAX PIC S9(9) COMP-5 VALUE 2097152.
       01 WK-TC-POOL-USED PIC S9(9) COMP-5.
       01 WK-POOL-OFF PIC S9(9) COMP-5.
       01 WK-POOL-LEN PIC S9(9) COMP-5.
       01 WK-TC-TABLE.
          05 WK-TC OCCURS 1024.
             10 WK-TC-ID-OFF PIC S9(9) COMP-5.
             10 WK-TC-ID-LEN PIC S9(9) COMP-5.
             10 WK-TC-TYPE-OFF PIC S9(9) COMP-5.
             10 WK-TC-TYPE-LEN PIC S9(9) COMP-5.
             10 WK-TC-NAME-OFF PIC S9(9) COMP-5.
             10 WK-TC-NAME-LEN PIC S9(9) COMP-5.
             10 WK-TC-ARGS-OFF PIC S9(9) COMP-5.
             10 WK-TC-ARGS-LEN PIC S9(9) COMP-5.
       01 WK-TOOL-ARGS PIC X(4194304).
       01 WK-TOOL-ARGLEN PIC S9(9) COMP-5.
       01 WK-TOOL-LIMIT-MS PIC S9(18) COMP-5.
       01 WK-TOOL-RAN PIC S9(4) COMP-5.
       01 WK-TOOL-ERR-PRESENT PIC S9(4) COMP-5.
       01 WK-TOOL-ERROR PIC X(8192).
       01 WK-TOOL-ERRORLEN PIC S9(9) COMP-5.
       01 WK-TOOL-CONTENT PIC X(2097152).
       01 WK-TOOL-CONTENTMAX PIC S9(9) COMP-5 VALUE 2097152.
       01 WK-TOOL-CONTENTLEN PIC S9(9) COMP-5.
       01 WK-TOOL-USED-PRESENT PIC S9(4) COMP-5.
       01 WK-TOOL-USER-US PIC S9(18) COMP-5.
       01 WK-TOOL-SYSTEM-US PIC S9(18) COMP-5.
       01 WK-TOOL-PEAK-RSS PIC S9(18) COMP-5.
       01 WK-TOOL-RSS-PRESENT PIC S9(4) COMP-5.
       01 WK-TOOL-DURATION PIC S9(18) COMP-5.
       01 WK-TOOL-OUT-PRESENT PIC S9(4) COMP-5.
       01 WK-TOOL-OUTPUT PIC X(1048576).
       01 WK-TOOL-OUTPUTLEN PIC S9(9) COMP-5.
       01 WK-TOOL-OMITTED PIC S9(18) COMP-5.
       01 WK-TOOL-ENDKIND PIC S9(4) COMP-5.
       01 WK-TOOL-ENDVAL PIC S9(9) COMP-5.
       01 WK-TOOL-FAILMSG PIC X(8192).
       01 WK-TOOL-FAILMSGLEN PIC S9(9) COMP-5.
       01 WK-TOOLCALLS-BAD PIC S9(4) COMP-5.
       01 WK-TOOLCALLS-ERR PIC X(512).
       01 WK-JSON-ROOT PIC S9(9) COMP-5.
       01 WK-JSON-CHILD PIC S9(9) COMP-5.
       01 WK-JSON-ITEM PIC S9(9) COMP-5.
       01 WK-JSON-CNT PIC S9(9) COMP-5.
       01 WK-JSON-TYPE PIC S9(9) COMP-5.
       01 WK-JSON-FUNC PIC S9(9) COMP-5.
       01 WK-JSON-NODE PIC S9(9) COMP-5.
       01 WK-JSON-OK PIC S9(9) COMP-5.
       01 WK-JSON-VAL PIC S9(18) COMP-5.
       01 WK-BLANK-FLAG PIC S9(4) COMP-5.
       01 WK-DUP-FLAG PIC S9(4) COMP-5.
       01 WK-DUP-IDX PIC S9(9) COMP-5.
       01 WK-JI PIC S9(9) COMP-5.
       01 WK-JC PIC X.
       01 WK-ANSWER-NOW PIC S9(4) COMP-5 VALUE 0.
       01 WK-AN-REQUEST PIC S9(4) COMP-5 VALUE 0.
       01 WK-AN-TIME PIC S9(4) COMP-5 VALUE 0.
       01 WK-AN-LATE PIC S9(4) COMP-5 VALUE 0.
       01 WK-IGNORED-INST PIC S9(4) COMP-5 VALUE 0.
       01 WK-ANSWER-NOW-TEXT PIC X(512).
       01 WK-ANSWER-NOW-LEN PIC S9(9) COMP-5.
       01 WK-ANSWER-PTR PIC S9(9) COMP-5.
       01 WK-LASTBUF PIC X(1048576).
       01 WK-LASTLEN PIC S9(9) COMP-5.
       01 WK-LAST-PRESENT PIC S9(4) COMP-5.
       01 WK-SPARE PIC S9(9) COMP-5.
       01 WK-KQ PIC S9(9) COMP-5 VALUE -1.
       01 WK-KQ-EXISTED PIC S9(9) COMP-5.
       01 WK-KQ-GOT PIC S9(9) COMP-5.
       01 WK-KQ-TIMEOUT PIC S9(9) COMP-5.
       01 WK-BUSY-COUNT PIC S9(9) COMP-5 VALUE 0.
       01 WK-BUSY-REPLY PIC S9(4) COMP-5 VALUE 0.
       01 WK-BUSY-RETRY PIC S9(4) COMP-5 VALUE 0.
       01 WK-BUSY-ALLOWED PIC S9(4) COMP-5 VALUE 0.
       01 WK-BUSY-ASKED PIC S9(18) COMP-5.
       01 WK-BUSY-DELAY-S PIC S9(18) COMP-5.
       01 WK-BUSY-END-MS PIC S9(18) COMP-5.
       01 WK-BUSY-TIMEOUT-S PIC S9(18) COMP-5.
       01 WK-BUSY-REQUIRED-MS PIC S9(18) COMP-5.
       01 WK-SLEEP-REMAIN PIC S9(18) COMP-5.
       01 WK-SLEEP-SLICE PIC S9(9) COMP-5.
       01 WK-SLEEP-N PIC S9(9) COMP-5 VALUE 0.
       01 WK-SLEEP-FDS PIC S9(9) COMP-5.
       01 WK-SLEEP-EVENTS PIC S9(9) COMP-5.
       01 WK-SLEEP-REVS PIC S9(9) COMP-5.
       01 WK-MAX64 PIC S9(18) COMP-5 VALUE 9223372036854775807.
       01 WK-CT-MEAS-PRESENT PIC S9(4) COMP-5.
       01 WK-CT-MEASURED PIC S9(18) COMP-5.
       01 WK-CT-ESTIMATED PIC S9(18) COMP-5.
       01 WK-CT-OUTPUTS PIC S9(18) COMP-5.
       01 WK-CT-REST PIC S9(18) COMP-5.
       01 WK-CT-ERR PIC X(512).
       01 WK-CT-NEW-PRESENT PIC S9(4) COMP-5.
       01 WK-CT-AFTER PIC S9(18) COMP-5.
       01 WK-CT-TOKENS PIC S9(18) COMP-5.
       01 WK-CT-ROOM PIC S9(18) COMP-5.
       01 WK-CT-AT PIC S9(18) COMP-5.
       01 WK-CT-AT-PRESENT PIC S9(4) COMP-5.
       01 WK-CT-TOTAL PIC S9(18) COMP-5.
       01 WK-CT-SAVED PIC S9(18) COMP-5.
       01 WK-CT-THRESH PIC S9(18) COMP-5.
       PROCEDURE DIVISION.
           MOVE 0 TO WK-FAIL
           MOVE SPACES TO WK-ERRMSG
           MOVE "JOURNAL" TO WK-APPEND-CTX
           MOVE 0 TO WK-ERRMSGLEN
           MOVE 0 TO WK-GIVEN-PRESENT WK-SYSTEM-PRESENT
           MOVE 0 TO WK-R-EFFORT-PRESENT WK-R-STREAM-PRESENT
           MOVE 0 TO WK-R-STREAM
           MOVE 0 TO WK-R-CONTEXT-PRESENT WK-R-CONTEXT
           MOVE 0 TO WK-R-SHORTEN-PRESENT WK-R-SHORTEN
           MOVE 5000 TO WK-TIMEOUT
           MOVE 20 TO WK-JOB-REQUESTS
           MOVE 600 TO WK-JOB-SECONDS
           MOVE 0 TO WK-JOB-TOOLCALLS WK-JOB-TOOLCALLS-PRESENT
           MOVE 1 TO WK-JOB-PID
           MOVE 0 TO WK-BUSY-COUNT WK-ANSWER-NOW
           MOVE 0 TO WK-IGNORED-INST WK-AN-REQUEST WK-AN-TIME
           MOVE 0 TO WK-BUSY-RETRY WK-BUSY-ALLOWED WK-BUSY-ASKED
           MOVE 0 TO WK-CHANGES WK-BY-USER WK-ROUTE-EXPLICIT
           MOVE 0 TO WK-CONFIGLEN WK-LEAD-ROLELEN
           MOVE 0 TO WK-WITH-TOOLS WK-VIEWLEN WK-SCHEMALEN
           MOVE 0 TO WK-REQUESTS-USED WK-TOOLCALLS-USED
           MOVE 0 TO WK-LOOP-DONE WK-TC-COUNT
           MOVE 0 TO WK-EFF-SYSTEMLEN WK-EFF-SYSTEM-PRESENT
           MOVE 0 TO WK-READS-JSONLEN WK-WRITES-JSONLEN
           MOVE 0 TO WK-WRITES-PRESENT
           PERFORM WK-SET-ANSWER-NOW
           PERFORM WK-READ-JOB
           IF WK-FAIL = 1
              PERFORM WK-FAIL-EXIT
           END-IF
           PERFORM WK-WATCH-LEAD
           IF WK-FAIL = 1
              PERFORM WK-FAIL-EXIT
           END-IF
           MOVE WK-CHANGES TO WK-EFF-CHANGES
           PERFORM WK-MKDIR
           IF WK-FAIL = 1
              PERFORM WK-FAIL-EXIT
           END-IF
           PERFORM WK-LOCK-RUN
           IF WK-FAIL = 1
              PERFORM WK-FAIL-EXIT
           END-IF
           PERFORM WK-CHECK-EXISTS
           IF WK-FAIL = 1
              PERFORM WK-FAIL-EXIT
           END-IF
           PERFORM WK-LOAD-CONTINUATION
           IF WK-FAIL = 1
              PERFORM WK-FAIL-EXIT
           END-IF
           PERFORM WK-RESOLVE-POLICY
           IF WK-FAIL = 1
              PERFORM WK-FAIL-EXIT
           END-IF
           IF WK-CONT-FLAG = 1
              PERFORM WK-APPLY-CONTINUATION
              IF WK-FAIL = 1
                 PERFORM WK-FAIL-EXIT
              END-IF
           ELSE
              PERFORM WK-PREPARE-VIEW
              IF WK-FAIL = 1
                 PERFORM WK-FAIL-EXIT
              END-IF
           END-IF
           IF WK-WITH-TOOLS = 1
              PERFORM WK-OPEN-SANDBOX
              IF WK-FAIL = 1
                 PERFORM WK-FAIL-EXIT
              END-IF
              PERFORM WK-BUILD-SCHEMA
              IF WK-FAIL = 1
                 PERFORM WK-FAIL-EXIT
              END-IF
           ELSE
              MOVE 1 TO WK-MAX-REQUESTS
           END-IF
           PERFORM WK-OPEN-TERMS
           IF WK-FAIL = 1
              PERFORM WK-FAIL-EXIT
           END-IF
           PERFORM WK-SAY
           IF WK-FAIL = 1
              PERFORM WK-FAIL-EXIT
           END-IF
           PERFORM WK-INSTALL-SIGNALS
           PERFORM WK-RUN-LOOP
           IF WK-FAIL = 1
              PERFORM WK-FAIL-EXIT
           END-IF
           PERFORM WK-UNLOCK-RUN
           DISPLAY '{"ok":true}'
           MOVE 0 TO RETURN-CODE
           STOP RUN.

       WK-FAIL-EXIT.
           PERFORM WK-UNLOCK-RUN
           PERFORM WK-EMIT-ERROR
           MOVE 1 TO RETURN-CODE
           STOP RUN.

       WK-UNLOCK-RUN.
           IF WK-LOCK-FD >= 0
              CALL "sp_flock_release" USING WK-LOCK-FD
           END-IF
           EXIT.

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

       WK-OPT-BOOL.
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO WK-BOOL-VAL WK-BOOL-PRESENT
           PERFORM WK-LOOKUP-KEY
           IF WK-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING WK-CHILD WK-TYPE
           EVALUATE WK-TYPE
              WHEN 7
                 CONTINUE
              WHEN 5
                 MOVE 1 TO WK-BOOL-VAL
                 MOVE 1 TO WK-BOOL-PRESENT
              WHEN 6
                 MOVE 0 TO WK-BOOL-VAL
                 MOVE 1 TO WK-BOOL-PRESENT
              WHEN OTHER
                 MOVE 1 TO WK-FAIL
                 MOVE SPACES TO WK-ERRMSG
                 STRING "field `" WK-KEY(1:WK-KEYLEN)
                   "`: expected bool"
                   DELIMITED BY SIZE INTO WK-ERRMSG
                 END-STRING
                 EXIT PARAGRAPH
           END-EVALUATE
           EXIT.

       WK-READ-JOB.
           MOVE 0 TO WK-INLEN
           CALL "sp_read_stdin" USING WK-IN WK-INMAX WK-INLEN
             RETURNING WK-RC
           IF WK-RC = 40
              MOVE 1 TO WK-FAIL
              MOVE "resource_limit: standard input too large"
                TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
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
      * Optional route context window and shortening threshold.
           MOVE "context_tokens" TO WK-KEY
           MOVE 14 TO WK-KEYLEN
           PERFORM WK-LOOKUP-KEY
           IF WK-CHILD > 0
              CALL "JSON-TYPE" USING WK-CHILD WK-TYPE
              EVALUATE WK-TYPE
                 WHEN 7
                    CONTINUE
                 WHEN 4
                    CALL "JSON-GET-INT" USING WK-CHILD WK-VAL WK-OK
                    IF WK-OK NOT = 1 OR WK-VAL < 0
                       MOVE 1 TO WK-FAIL
                       MOVE "field `context_tokens`: invalid value"
                         TO WK-ERRMSG
                       EXIT PARAGRAPH
                    END-IF
                    MOVE 1 TO WK-R-CONTEXT-PRESENT
                    MOVE WK-VAL TO WK-R-CONTEXT
                 WHEN OTHER
                    MOVE 1 TO WK-FAIL
                    MOVE "field `context_tokens`: expected integer"
                      TO WK-ERRMSG
                    EXIT PARAGRAPH
              END-EVALUATE
           END-IF
           IF WK-R-CONTEXT-PRESENT = 1 AND WK-R-CONTEXT = 0
              MOVE 1 TO WK-FAIL
              MOVE "route.context_tokens must be positive"
                TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           MOVE "shorten_at" TO WK-KEY
           MOVE 10 TO WK-KEYLEN
           PERFORM WK-LOOKUP-KEY
           IF WK-CHILD > 0
              CALL "JSON-TYPE" USING WK-CHILD WK-TYPE
              EVALUATE WK-TYPE
                 WHEN 7
                    CONTINUE
                 WHEN 4
                    CALL "JSON-GET-INT" USING WK-CHILD WK-VAL WK-OK
                    IF WK-OK NOT = 1 OR WK-VAL < 0
                       MOVE 1 TO WK-FAIL
                       MOVE "field `shorten_at`: invalid value"
                         TO WK-ERRMSG
                       EXIT PARAGRAPH
                    END-IF
                    MOVE 1 TO WK-R-SHORTEN-PRESENT
                    MOVE WK-VAL TO WK-R-SHORTEN
                 WHEN OTHER
                    MOVE 1 TO WK-FAIL
                    MOVE "field `shorten_at`: expected integer"
                      TO WK-ERRMSG
                    EXIT PARAGRAPH
              END-EVALUATE
           END-IF
           IF WK-R-SHORTEN-PRESENT = 1
              IF WK-R-SHORTEN < 1000 OR
                 (WK-R-CONTEXT-PRESENT = 1 AND
                  WK-R-SHORTEN > WK-R-CONTEXT)
                 MOVE 1 TO WK-FAIL
                 MOVE SPACES TO WK-ERRMSG
                 STRING "route.shorten_at must be at least 1000 and "
                   "at most route.context_tokens" DELIMITED BY SIZE
                   INTO WK-ERRMSG
                 END-STRING
                 EXIT PARAGRAPH
              END-IF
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
      * Lead role defaults to the subagent role.
           MOVE "lead_role" TO WK-KEY
           MOVE 9 TO WK-KEYLEN
           PERFORM WK-OPT-STR
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF WK-FIELD-PRESENT = 1 AND WK-STRLEN > 0
              IF WK-STRLEN > 256
                 MOVE 1 TO WK-FAIL
                 MOVE "field `lead_role`: too long" TO WK-ERRMSG
                 EXIT PARAGRAPH
              END-IF
              MOVE WK-STR(1:WK-STRLEN)
                TO WK-LEAD-ROLE(1:WK-STRLEN)
              MOVE WK-STRLEN TO WK-LEAD-ROLELEN
           ELSE
              IF WK-ROLELEN > 0
                 MOVE WK-ROLE(1:WK-ROLELEN)
                   TO WK-LEAD-ROLE(1:WK-ROLELEN)
              END-IF
              MOVE WK-ROLELEN TO WK-LEAD-ROLELEN
           END-IF
      * Config directory, defaulting to $HOME/.config/skein.
           MOVE "config_dir" TO WK-KEY
           MOVE 10 TO WK-KEYLEN
           PERFORM WK-OPT-STR
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF WK-FIELD-PRESENT = 1
              IF WK-STRLEN < 1 OR WK-STRLEN > 4096
                 MOVE 1 TO WK-FAIL
                 MOVE "field `config_dir`: invalid length"
                   TO WK-ERRMSG
                 EXIT PARAGRAPH
              END-IF
              MOVE WK-STR(1:WK-STRLEN)
                TO WK-CONFIG(1:WK-STRLEN)
              MOVE WK-STRLEN TO WK-CONFIGLEN
           ELSE
              MOVE SPACES TO WK-HOME
              ACCEPT WK-HOME FROM ENVIRONMENT "HOME"
              MOVE 0 TO WK-HOMELEN
              PERFORM VARYING WK-I FROM 4096 BY -1
                 UNTIL WK-I < 1
                 IF WK-HOME(WK-I:1) NOT = SPACE
                    MOVE WK-I TO WK-HOMELEN
                    EXIT PERFORM
                 END-IF
              END-PERFORM
              IF WK-HOMELEN < 1
                 MOVE 1 TO WK-FAIL
                 MOVE "missing config_dir and HOME" TO WK-ERRMSG
                 EXIT PARAGRAPH
              END-IF
              IF WK-HOMELEN + 14 > 4096
                 MOVE 1 TO WK-FAIL
                 MOVE "config path too long" TO WK-ERRMSG
                 EXIT PARAGRAPH
              END-IF
              MOVE WK-HOME(1:WK-HOMELEN)
                TO WK-CONFIG(1:WK-HOMELEN)
              MOVE "/.config/skein"
                TO WK-CONFIG(WK-HOMELEN + 1:14)
              COMPUTE WK-CONFIGLEN = WK-HOMELEN + 14
           END-IF
      * Model request limit.
           MOVE "requests" TO WK-KEY
           MOVE 8 TO WK-KEYLEN
           PERFORM WK-LOOKUP-KEY
           IF WK-CHILD > 0
              CALL "JSON-TYPE" USING WK-CHILD WK-TYPE
              EVALUATE WK-TYPE
                 WHEN 7
                    CONTINUE
                 WHEN 4
                    CALL "JSON-GET-INT" USING WK-CHILD WK-VAL WK-OK
                    IF WK-OK NOT = 1 OR WK-VAL < 0 OR
                       WK-VAL > 2147483647
                       MOVE 1 TO WK-FAIL
                       MOVE "field `requests`: invalid value"
                         TO WK-ERRMSG
                       EXIT PARAGRAPH
                    END-IF
                    MOVE WK-VAL TO WK-JOB-REQUESTS
                 WHEN OTHER
                    MOVE 1 TO WK-FAIL
                    MOVE "field `requests`: expected integer"
                      TO WK-ERRMSG
                    EXIT PARAGRAPH
              END-EVALUATE
           END-IF
      * Optional lead process ID. Value 1 is a synthetic placeholder
      * used by tests and is not watched.
           MOVE "pid" TO WK-KEY
           MOVE 3 TO WK-KEYLEN
           PERFORM WK-LOOKUP-KEY
           IF WK-CHILD > 0
              CALL "JSON-TYPE" USING WK-CHILD WK-TYPE
              EVALUATE WK-TYPE
                 WHEN 7
                    CONTINUE
                 WHEN 4
                    CALL "JSON-GET-INT" USING WK-CHILD WK-VAL WK-OK
                    IF WK-OK NOT = 1 OR WK-VAL < 0 OR
                       WK-VAL > 2147483647
                       MOVE 1 TO WK-FAIL
                       MOVE "field `pid`: invalid value"
                         TO WK-ERRMSG
                       EXIT PARAGRAPH
                    END-IF
                    MOVE WK-VAL TO WK-JOB-PID
                 WHEN OTHER
                    MOVE 1 TO WK-FAIL
                    MOVE "field `pid`: expected integer"
                      TO WK-ERRMSG
                    EXIT PARAGRAPH
              END-EVALUATE
           END-IF
      * Optional tool call limit.
           MOVE "tool_calls" TO WK-KEY
           MOVE 10 TO WK-KEYLEN
           PERFORM WK-LOOKUP-KEY
           IF WK-CHILD > 0
              CALL "JSON-TYPE" USING WK-CHILD WK-TYPE
              EVALUATE WK-TYPE
                 WHEN 7
                    CONTINUE
                 WHEN 4
                    CALL "JSON-GET-INT" USING WK-CHILD WK-VAL WK-OK
                    IF WK-OK NOT = 1 OR WK-VAL < 0 OR
                       WK-VAL > 2147483647
                       MOVE 1 TO WK-FAIL
                       MOVE "field `tool_calls`: invalid value"
                         TO WK-ERRMSG
                       EXIT PARAGRAPH
                    END-IF
                    MOVE 1 TO WK-JOB-TOOLCALLS-PRESENT
                    MOVE WK-VAL TO WK-JOB-TOOLCALLS
                 WHEN OTHER
                    MOVE 1 TO WK-FAIL
                    MOVE "field `tool_calls`: expected integer"
                      TO WK-ERRMSG
                    EXIT PARAGRAPH
              END-EVALUATE
           END-IF
      * Wall time limit in seconds.
           MOVE "seconds" TO WK-KEY
           MOVE 7 TO WK-KEYLEN
           PERFORM WK-LOOKUP-KEY
           IF WK-CHILD > 0
              CALL "JSON-TYPE" USING WK-CHILD WK-TYPE
              EVALUATE WK-TYPE
                 WHEN 7
                    CONTINUE
                 WHEN 4
                    CALL "JSON-GET-INT" USING WK-CHILD WK-VAL WK-OK
                    IF WK-OK NOT = 1 OR WK-VAL < 0 OR
                       WK-VAL > 2147483647
                       MOVE 1 TO WK-FAIL
                       MOVE "field `seconds`: invalid value"
                         TO WK-ERRMSG
                       EXIT PARAGRAPH
                    END-IF
                    MOVE WK-VAL TO WK-JOB-SECONDS
                 WHEN OTHER
                    MOVE 1 TO WK-FAIL
                    MOVE "field `seconds`: expected integer"
                      TO WK-ERRMSG
                    EXIT PARAGRAPH
              END-EVALUATE
           END-IF
      * Optional booleans.
           MOVE "changes" TO WK-KEY
           MOVE 7 TO WK-KEYLEN
           PERFORM WK-OPT-BOOL
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF WK-BOOL-PRESENT = 1
              MOVE WK-BOOL-VAL TO WK-CHANGES
           END-IF
           MOVE "by_user" TO WK-KEY
           MOVE 7 TO WK-KEYLEN
           PERFORM WK-OPT-BOOL
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF WK-BOOL-PRESENT = 1
              MOVE WK-BOOL-VAL TO WK-BY-USER
           END-IF
           MOVE "route_explicit" TO WK-KEY
           MOVE 14 TO WK-KEYLEN
           PERFORM WK-OPT-BOOL
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF WK-BOOL-PRESENT = 1
              MOVE WK-BOOL-VAL TO WK-ROUTE-EXPLICIT
           END-IF
           EXIT.

       WK-RESOLVE-POLICY.
           IF WK-R-NAMELEN > 256
              MOVE 1 TO WK-FAIL
              MOVE "field `name`: too long" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO WK-RP-ERR
           MOVE 0 TO WK-VIEWLEN WK-EFF-SYSTEMLEN
           MOVE 0 TO WK-EFF-SYSTEM-PRESENT
           MOVE 0 TO WK-MAX-REQUESTS WK-MAX-TOOLCALLS
           MOVE 0 TO WK-MAX-WALL-S
           CALL "ROLE-POLICY-RESOLVE" USING
             WK-CONFIG WK-CONFIGLEN
             WK-FOLDER WK-FOLDERLEN
             WK-ROLE WK-ROLELEN
             WK-LEAD-ROLE WK-LEAD-ROLELEN
             WK-R-NAME WK-R-NAMELEN
             WK-R-BILLING WK-R-BILLINGLEN
             WK-BY-USER
             WK-ROUTE-EXPLICIT
             WK-EFF-CHANGES
             WK-JOB-REQUESTS
             WK-JOB-TOOLCALLS-PRESENT WK-JOB-TOOLCALLS
             WK-JOB-SECONDS
             WK-SYSTEM WK-SYSTEMLEN WK-SYSTEM-PRESENT
             WK-VIEW WK-VIEWMAX WK-VIEWLEN
             WK-EFF-SYSTEM WK-SYSTEMMAX WK-EFF-SYSTEMLEN
             WK-EFF-SYSTEM-PRESENT
             WK-MAX-REQUESTS WK-MAX-TOOLCALLS WK-MAX-WALL-S
             WK-RP-ERR
           IF WK-RP-ERR NOT = SPACES
              MOVE 1 TO WK-FAIL
              MOVE WK-RP-ERR TO WK-ERRMSG
           END-IF
           EXIT.

       WK-PREPARE-VIEW.
           MOVE 0 TO WK-WITH-TOOLS
           MOVE "[]" TO WK-READS-JSON(1:2)
           MOVE 2 TO WK-READS-JSONLEN
           MOVE 0 TO WK-WRITES-JSONLEN WK-WRITES-PRESENT
           IF WK-VIEWLEN = 4
              IF WK-VIEW(1:4) = "null"
                 MOVE 60 TO WK-VIEW-TIMEOUT-S
                 EXIT PARAGRAPH
              END-IF
           END-IF
           IF WK-VIEWLEN <= 0
              MOVE 1 TO WK-FAIL
              MOVE "invalid effective view" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO WK-WITH-TOOLS
           MOVE SPACES TO WK-JERR
           CALL "JSON-PARSE" USING WK-VIEW WK-VIEWLEN WK-JSON-ROOT
             WK-JERR WK-JERRPOS
           IF WK-JSON-ROOT = 0
              MOVE 1 TO WK-FAIL
              MOVE "invalid effective view JSON" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           MOVE WK-JSON-ROOT TO WK-JSON-NODE
           MOVE "read" TO WK-KEY
           MOVE 4 TO WK-KEYLEN
           CALL "JSON-FIND" USING WK-JSON-NODE WK-KEY WK-KEYLEN
             WK-JSON-CHILD
           IF WK-JSON-CHILD = 0
              MOVE 1 TO WK-FAIL
              MOVE "effective view missing read" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO WK-READS-JSONLEN
           CALL "JSON-RAW" USING WK-JSON-CHILD WK-READS-JSON
             WK-STRMAX WK-READS-JSONLEN WK-JERR
           IF WK-JERR NOT = SPACES OR WK-READS-JSONLEN < 1
              MOVE 1 TO WK-FAIL
              MOVE "cannot encode effective view read"
                TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           MOVE WK-JSON-ROOT TO WK-JSON-NODE
           MOVE "write" TO WK-KEY
           MOVE 5 TO WK-KEYLEN
           CALL "JSON-FIND" USING WK-JSON-NODE WK-KEY WK-KEYLEN
             WK-JSON-CHILD
           IF WK-JSON-CHILD = 0
              MOVE 0 TO WK-WRITES-JSONLEN WK-WRITES-PRESENT
           ELSE
              CALL "JSON-ARRAY-COUNT" USING WK-JSON-CHILD
                WK-JSON-CNT
              IF WK-JSON-CNT > 0
                 MOVE 0 TO WK-WRITES-JSONLEN
                 CALL "JSON-RAW" USING WK-JSON-CHILD WK-WRITES-JSON
                   WK-STRMAX WK-WRITES-JSONLEN WK-JERR
                 IF WK-JERR NOT = SPACES OR WK-WRITES-JSONLEN < 1
                    MOVE 1 TO WK-FAIL
                    MOVE "cannot encode effective view write"
                      TO WK-ERRMSG
                    EXIT PARAGRAPH
                 END-IF
                 MOVE 1 TO WK-WRITES-PRESENT
              END-IF
           END-IF
           MOVE WK-JSON-ROOT TO WK-JSON-NODE
           MOVE "timeout_seconds" TO WK-KEY
           MOVE 15 TO WK-KEYLEN
           CALL "JSON-FIND" USING WK-JSON-NODE WK-KEY WK-KEYLEN
             WK-JSON-CHILD
           IF WK-JSON-CHILD = 0
              MOVE 60 TO WK-VIEW-TIMEOUT-S
           ELSE
              CALL "JSON-GET-INT" USING WK-JSON-CHILD WK-JSON-VAL
                WK-JSON-OK
              IF WK-JSON-OK NOT = 1 OR WK-JSON-VAL <= 0 OR
                 WK-JSON-VAL > 2147483647
                 MOVE 1 TO WK-FAIL
                 MOVE "invalid effective view timeout" TO WK-ERRMSG
                 EXIT PARAGRAPH
              END-IF
              MOVE WK-JSON-VAL TO WK-VIEW-TIMEOUT-S
           END-IF
           EXIT.

       WK-OPEN-SANDBOX.
           MOVE SPACES TO WK-RP-ERR
           MOVE 0 TO WK-CREDLEN
           CALL "SANDBOX-OPEN" USING WK-VIEW WK-VIEWLEN
             WK-CRED WK-CREDLEN WK-RP-ERR
           IF WK-RP-ERR NOT = SPACES
              MOVE 1 TO WK-FAIL
              MOVE WK-RP-ERR TO WK-ERRMSG
           END-IF
           EXIT.

       WK-BUILD-SCHEMA.
           MOVE 0 TO WK-SCHEMALEN
           MOVE SPACES TO WK-RP-ERR
           CALL "TOOL-SCHEMA" USING WK-VIEW WK-VIEWLEN
             WK-MAX-REQUESTS WK-STR WK-STRMAX WK-SCHEMALEN
             WK-RP-ERR
           IF WK-RP-ERR NOT = SPACES
              MOVE 1 TO WK-FAIL
              MOVE WK-RP-ERR TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           IF WK-SCHEMALEN + 2 > WK-SCHEMAMAX
              MOVE 1 TO WK-FAIL
              MOVE "resource_limit: tool schema too large"
                TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           IF WK-SCHEMALEN > 0
              MOVE "[" TO WK-SCHEMA(1:1)
              MOVE WK-STR(1:WK-SCHEMALEN)
                TO WK-SCHEMA(2:WK-SCHEMALEN)
              MOVE "]" TO WK-SCHEMA(WK-SCHEMALEN + 2:1)
              ADD 2 TO WK-SCHEMALEN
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
           COMPUTE WK-LOCK-PATHLEN = WK-THREAD-DIRLEN + 12
           IF WK-LOCK-PATHLEN > 4096
              MOVE 1 TO WK-FAIL
              MOVE "path too long" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           MOVE WK-THREAD-DIR(1:WK-THREAD-DIRLEN)
             TO WK-LOCK-PATH(1:WK-THREAD-DIRLEN)
           STRING "/writer.lock" DELIMITED BY SIZE
             INTO WK-LOCK-PATH(WK-THREAD-DIRLEN + 1:12)
           END-STRING
           CALL "sp_sha256" USING WK-EMPTY WK-ZERO WK-THREAD-DIR
             WK-THREAD-DIRLEN WK-SHA
           MOVE WK-SHA(1:32) TO WK-THREAD-ID
           EXIT.

       WK-LOCK-RUN.
           MOVE -1 TO WK-LOCK-FD
           MOVE 0 TO WK-LOCK-ERR
           CALL "sp_flock_hold" USING WK-LOCK-PATH
             WK-LOCK-PATHLEN WK-LOCK-FD WK-LOCK-ERR
             RETURNING WK-LOCK-RC
           IF WK-LOCK-FD < 0
              MOVE 1 TO WK-FAIL
              IF WK-LOCK-ERR = 35
                 MOVE SPACES TO WK-ERRMSG
                 STRING "writer_locked: another process is using"
                   " this thread"
                   DELIMITED BY SIZE INTO WK-ERRMSG
                 END-STRING
              ELSE
                 MOVE WK-LOCK-ERR TO WK-NUM-VAL
                 PERFORM WK-FMT-NUM
                 MOVE SPACES TO WK-ERRMSG
                 STRING "lock error: "
                   WK-FMT-X2(1:WK-NUMLEN)
                   DELIMITED BY SIZE INTO WK-ERRMSG
                 END-STRING
              END-IF
           END-IF
           EXIT.

       WK-CHECK-EXISTS.
           CALL "sp_file_exists" USING WK-JOURNAL-PATH
             WK-JOURNAL-PATHLEN WK-EXISTS RETURNING WK-RC
           IF WK-RC NOT = 0
              MOVE 1 TO WK-FAIL
              MOVE "cannot check journal" TO WK-ERRMSG
           END-IF
           EXIT.

       WK-LOAD-CONTINUATION.
           MOVE 0 TO WK-CONT-FLAG WK-CONT-TERMS-FOUND
           MOVE 0 TO WK-CONT-ROLELEN WK-CONT-FOLDERLEN
           MOVE 0 TO WK-CONT-SYSTEMLEN WK-CONT-SYSTEM-PRESENT
           MOVE 0 TO WK-CONT-READ-COUNT WK-CONT-WRITE-COUNT
           MOVE 0 TO WK-CR-READ-COUNT WK-CR-WRITE-COUNT
           MOVE 0 TO WK-READS-JSONLEN WK-WRITES-JSONLEN
           MOVE 0 TO WK-WRITES-PRESENT
           MOVE 0 TO WK-CONT-R-NAMELEN WK-CONT-R-URLLEN
           MOVE 0 TO WK-CONT-R-MODELLEN WK-CONT-R-BILLINGLEN
           MOVE 0 TO WK-CONT-R-EFFORTLEN
           MOVE 0 TO WK-CONT-R-EFFORT-PRESENT
           MOVE 0 TO WK-CONT-R-STREAM WK-CONT-R-OTHER
           MOVE 0 TO WK-REC-COUNT
           IF WK-EXISTS NOT = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO WK-CONT-FLAG
           MOVE SPACES TO WK-RP-ERR
           CALL "JOURNAL-READ" USING WK-THREAD-DIR
             WK-THREAD-DIRLEN WK-RP-ERR WK-TAILCODE
             WK-TAILOFF WK-TAILDETAIL
           IF WK-RP-ERR NOT = SPACES
              MOVE 1 TO WK-FAIL
              MOVE "cannot read journal" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           IF WK-TAILCODE NOT = 0
              MOVE 1 TO WK-FAIL
              MOVE "the last record is incomplete or corrupt"
                TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           CALL "JOURNAL-RECORD-COUNT" USING WK-REC-COUNT
           PERFORM VARYING WK-REC-IDX FROM 1 BY 1
              UNTIL WK-REC-IDX > WK-REC-COUNT OR WK-FAIL = 1
              CALL "JOURNAL-RECORD-KIND" USING WK-REC-IDX
                WK-REC-KIND
              IF WK-REC-KIND = 1
                 PERFORM WK-CONT-READ-OPEN
              END-IF
              IF WK-REC-KIND = 2 AND WK-FAIL = 0
                 PERFORM WK-CONT-READ-TERMS
              END-IF
           END-PERFORM
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF WK-CONT-TERMS-FOUND NOT = 1
              MOVE 1 TO WK-FAIL
              MOVE "the thread has no recorded terms" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           PERFORM WK-CONT-CHECK-ROLE
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM WK-CONT-CHECK-ROUTE
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM WK-CONT-CHECK-WRITES
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF WK-CONT-FOLDERLEN > 0
              MOVE WK-CONT-FOLDER(1:WK-CONT-FOLDERLEN)
                TO WK-FOLDER(1:WK-CONT-FOLDERLEN)
           END-IF
           MOVE WK-CONT-FOLDERLEN TO WK-FOLDERLEN
           IF WK-CONT-WRITE-COUNT > 0
              MOVE 1 TO WK-EFF-CHANGES
           ELSE
              MOVE 0 TO WK-EFF-CHANGES
           END-IF
           EXIT.

       WK-CONT-READ-OPEN.
           MOVE 0 TO WK-CONT-ROLELEN
           MOVE SPACES TO WK-CONT-ROLE WK-ERRBUF
           MOVE 0 TO WK-PAYLOADLEN
           CALL "JOURNAL-RECORD-PAYLOAD" USING WK-REC-IDX
             WK-PAYLOAD WK-RECPAYLOADMAX WK-PAYLOADLEN WK-ERRBUF
           IF FUNCTION TRIM(WK-ERRBUF) NOT = SPACES
              MOVE 1 TO WK-FAIL
              MOVE "cannot read journal record" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO WK-JERR
           CALL "JSON-PARSE" USING WK-PAYLOAD WK-PAYLOADLEN
             WK-JSON-ROOT WK-JERR WK-JERRPOS
           IF WK-JSON-ROOT = 0
              MOVE 1 TO WK-FAIL
              MOVE "cannot parse journal record" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           MOVE WK-JSON-ROOT TO WK-NODE
           MOVE "role" TO WK-KEY
           MOVE 4 TO WK-KEYLEN
           PERFORM WK-OPT-STR
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF WK-FIELD-PRESENT = 1 AND WK-STRLEN > 0
              IF WK-STRLEN > 256
                 MOVE 1 TO WK-FAIL
                 MOVE "invalid recorded role" TO WK-ERRMSG
                 EXIT PARAGRAPH
              END-IF
              MOVE WK-STR(1:WK-STRLEN)
                TO WK-CONT-ROLE(1:WK-STRLEN)
              MOVE WK-STRLEN TO WK-CONT-ROLELEN
           END-IF
           EXIT.

       WK-CONT-READ-TERMS.
           MOVE 0 TO WK-CONT-FOLDERLEN WK-CONT-SYSTEMLEN
           MOVE 0 TO WK-CONT-SYSTEM-PRESENT
           MOVE 0 TO WK-CONT-READ-COUNT WK-CONT-WRITE-COUNT
           MOVE 0 TO WK-CR-READ-COUNT WK-CR-WRITE-COUNT
           MOVE 0 TO WK-READS-JSONLEN WK-WRITES-JSONLEN
           MOVE 0 TO WK-WRITES-PRESENT
           MOVE 0 TO WK-CONT-R-NAMELEN WK-CONT-R-URLLEN
           MOVE 0 TO WK-CONT-R-MODELLEN WK-CONT-R-BILLINGLEN
           MOVE 0 TO WK-CONT-R-EFFORTLEN
           MOVE 0 TO WK-CONT-R-EFFORT-PRESENT
           MOVE 0 TO WK-CONT-R-STREAM WK-CONT-R-OTHER
           MOVE SPACES TO WK-ERRBUF
           MOVE 0 TO WK-PAYLOADLEN
           CALL "JOURNAL-RECORD-PAYLOAD" USING WK-REC-IDX
             WK-PAYLOAD WK-RECPAYLOADMAX WK-PAYLOADLEN WK-ERRBUF
           IF FUNCTION TRIM(WK-ERRBUF) NOT = SPACES
              MOVE 1 TO WK-FAIL
              MOVE "cannot read journal record" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO WK-JERR
           CALL "JSON-PARSE" USING WK-PAYLOAD WK-PAYLOADLEN
             WK-JSON-ROOT WK-JERR WK-JERRPOS
           IF WK-JSON-ROOT = 0
              MOVE 1 TO WK-FAIL
              MOVE "cannot parse journal record" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           MOVE WK-JSON-ROOT TO WK-NODE
           MOVE "folder" TO WK-KEY
           MOVE 6 TO WK-KEYLEN
           PERFORM WK-REQ-STR
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF WK-STRLEN > 4096
              MOVE 1 TO WK-FAIL
              MOVE "invalid recorded folder" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           IF WK-STRLEN > 0
              MOVE WK-STR(1:WK-STRLEN)
                TO WK-CONT-FOLDER(1:WK-STRLEN)
           END-IF
           MOVE WK-STRLEN TO WK-CONT-FOLDERLEN
           MOVE "system" TO WK-KEY
           MOVE 6 TO WK-KEYLEN
           PERFORM WK-OPT-STR
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF WK-FIELD-PRESENT = 1
              IF WK-STRLEN > WK-SYSTEMMAX
                 MOVE 1 TO WK-FAIL
                 MOVE "resource_limit: recorded system too large"
                   TO WK-ERRMSG
                 EXIT PARAGRAPH
              END-IF
              IF WK-STRLEN > 0
                 MOVE WK-STR(1:WK-STRLEN)
                   TO WK-CONT-SYSTEM(1:WK-STRLEN)
              END-IF
              MOVE WK-STRLEN TO WK-CONT-SYSTEMLEN
              MOVE 1 TO WK-CONT-SYSTEM-PRESENT
           END-IF
      * Recorded reads.
           MOVE "reads" TO WK-KEY
           MOVE 5 TO WK-KEYLEN
           PERFORM WK-LOOKUP-KEY
           IF WK-CHILD > 0
              CALL "JSON-TYPE" USING WK-CHILD WK-TYPE
              IF WK-TYPE = 2
                 CALL "JSON-ARRAY-COUNT" USING WK-CHILD
                   WK-CONT-READ-COUNT
                 IF WK-CONT-READ-COUNT > 32
                    MOVE 1 TO WK-FAIL
                    MOVE "resource_limit: recorded reads too many"
                      TO WK-ERRMSG
                    EXIT PARAGRAPH
                 END-IF
                 MOVE WK-CONT-READ-COUNT TO WK-CR-READ-COUNT
                 MOVE SPACES TO WK-JERR
                 CALL "JSON-RAW" USING WK-CHILD WK-READS-JSON
                   WK-STRMAX WK-READS-JSONLEN WK-JERR
                 IF FUNCTION TRIM(WK-JERR) NOT = SPACES OR
                    WK-READS-JSONLEN < 1
                    MOVE 1 TO WK-FAIL
                    MOVE "invalid recorded reads" TO WK-ERRMSG
                    EXIT PARAGRAPH
                 END-IF
                 PERFORM VARYING WK-I FROM 1 BY 1
                    UNTIL WK-I > WK-CONT-READ-COUNT
                    CALL "JSON-ARRAY-AT" USING WK-CHILD WK-I
                      WK-JSON-ITEM
                    MOVE SPACES TO WK-JERR
                    MOVE 0 TO WK-STRLEN
                    CALL "JSON-GET-STRING" USING WK-JSON-ITEM
                      WK-STR WK-STRMAX WK-STRLEN WK-JERR
                    IF FUNCTION TRIM(WK-JERR) NOT = SPACES OR
                       WK-STRLEN > 4096
                       MOVE 1 TO WK-FAIL
                       MOVE "invalid recorded reads" TO WK-ERRMSG
                       EXIT PARAGRAPH
                    END-IF
                    IF WK-STRLEN > 0
                       MOVE WK-STR(1:WK-STRLEN)
                         TO WK-CR-READ-TEXT(WK-I)(1:WK-STRLEN)
                    END-IF
                    MOVE WK-STRLEN TO WK-CR-READ-LEN(WK-I)
                 END-PERFORM
              ELSE
                 IF WK-TYPE NOT = 7
                    MOVE 1 TO WK-FAIL
                    MOVE "invalid recorded reads" TO WK-ERRMSG
                    EXIT PARAGRAPH
                 END-IF
              END-IF
           END-IF
      * Recorded writes.
           MOVE WK-JSON-ROOT TO WK-NODE
           MOVE "writes" TO WK-KEY
           MOVE 6 TO WK-KEYLEN
           PERFORM WK-LOOKUP-KEY
           IF WK-CHILD > 0
              CALL "JSON-TYPE" USING WK-CHILD WK-TYPE
              IF WK-TYPE = 2
                 CALL "JSON-ARRAY-COUNT" USING WK-CHILD
                   WK-CONT-WRITE-COUNT
                 IF WK-CONT-WRITE-COUNT > 32
                    MOVE 1 TO WK-FAIL
                    MOVE "resource_limit: recorded writes too many"
                      TO WK-ERRMSG
                    EXIT PARAGRAPH
                 END-IF
                 MOVE WK-CONT-WRITE-COUNT TO WK-CR-WRITE-COUNT
                 IF WK-CONT-WRITE-COUNT > 0
                    MOVE SPACES TO WK-JERR
                    CALL "JSON-RAW" USING WK-CHILD
                      WK-WRITES-JSON WK-STRMAX
                      WK-WRITES-JSONLEN WK-JERR
                    IF FUNCTION TRIM(WK-JERR) NOT = SPACES OR
                       WK-WRITES-JSONLEN < 1
                       MOVE 1 TO WK-FAIL
                       MOVE "invalid recorded writes" TO WK-ERRMSG
                       EXIT PARAGRAPH
                    END-IF
                    MOVE 1 TO WK-WRITES-PRESENT
                    PERFORM VARYING WK-I FROM 1 BY 1
                       UNTIL WK-I > WK-CONT-WRITE-COUNT
                       CALL "JSON-ARRAY-AT" USING WK-CHILD WK-I
                         WK-JSON-ITEM
                       MOVE SPACES TO WK-JERR
                       MOVE 0 TO WK-STRLEN
                       CALL "JSON-GET-STRING" USING WK-JSON-ITEM
                         WK-STR WK-STRMAX WK-STRLEN WK-JERR
                       IF FUNCTION TRIM(WK-JERR) NOT = SPACES OR
                          WK-STRLEN > 4096
                          MOVE 1 TO WK-FAIL
                          MOVE "invalid recorded writes" TO WK-ERRMSG
                          EXIT PARAGRAPH
                       END-IF
                       IF WK-STRLEN > 0
                          MOVE WK-STR(1:WK-STRLEN)
                            TO WK-CR-WRITE-TEXT(WK-I)
                              (1:WK-STRLEN)
                       END-IF
                       MOVE WK-STRLEN TO WK-CR-WRITE-LEN(WK-I)
                    END-PERFORM
                 END-IF
              ELSE
                 IF WK-TYPE NOT = 7
                    MOVE 1 TO WK-FAIL
                    MOVE "invalid recorded writes" TO WK-ERRMSG
                    EXIT PARAGRAPH
                 END-IF
              END-IF
           END-IF
      * Recorded route.
           MOVE WK-JSON-ROOT TO WK-NODE
           MOVE "route" TO WK-KEY
           MOVE 5 TO WK-KEYLEN
           PERFORM WK-LOOKUP-KEY
           IF WK-CHILD = 0
              MOVE 1 TO WK-FAIL
              MOVE "invalid recorded route" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING WK-CHILD WK-TYPE
           IF WK-TYPE NOT = 1
              MOVE 1 TO WK-FAIL
              MOVE "invalid recorded route" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           MOVE WK-CHILD TO WK-NODE
           MOVE "name" TO WK-KEY
           MOVE 4 TO WK-KEYLEN
           PERFORM WK-REQ-STR
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF WK-STRLEN > 1024
              MOVE 1 TO WK-FAIL
              MOVE "invalid recorded route name" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           IF WK-STRLEN > 0
              MOVE WK-STR(1:WK-STRLEN)
                TO WK-CONT-R-NAME(1:WK-STRLEN)
           END-IF
           MOVE WK-STRLEN TO WK-CONT-R-NAMELEN
           MOVE "base_url" TO WK-KEY
           MOVE 8 TO WK-KEYLEN
           PERFORM WK-REQ-STR
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF WK-STRLEN > 1024
              MOVE 1 TO WK-FAIL
              MOVE "invalid recorded route base_url" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           IF WK-STRLEN > 0
              MOVE WK-STR(1:WK-STRLEN)
                TO WK-CONT-R-URL(1:WK-STRLEN)
           END-IF
           MOVE WK-STRLEN TO WK-CONT-R-URLLEN
           MOVE "model" TO WK-KEY
           MOVE 5 TO WK-KEYLEN
           PERFORM WK-REQ-STR
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF WK-STRLEN > 512
              MOVE 1 TO WK-FAIL
              MOVE "invalid recorded route model" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           IF WK-STRLEN > 0
              MOVE WK-STR(1:WK-STRLEN)
                TO WK-CONT-R-MODEL(1:WK-STRLEN)
           END-IF
           MOVE WK-STRLEN TO WK-CONT-R-MODELLEN
           MOVE "billing" TO WK-KEY
           MOVE 7 TO WK-KEYLEN
           PERFORM WK-REQ-STR
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF WK-STRLEN > 32
              MOVE 1 TO WK-FAIL
              MOVE "invalid recorded route billing" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           IF WK-STRLEN > 0
              MOVE WK-STR(1:WK-STRLEN)
                TO WK-CONT-R-BILLING(1:WK-STRLEN)
           END-IF
           MOVE WK-STRLEN TO WK-CONT-R-BILLINGLEN
           MOVE "effort" TO WK-KEY
           MOVE 6 TO WK-KEYLEN
           PERFORM WK-OPT-STR
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF WK-FIELD-PRESENT = 1
              IF WK-STRLEN > 256
                 MOVE 1 TO WK-FAIL
                 MOVE "invalid recorded route effort" TO WK-ERRMSG
                 EXIT PARAGRAPH
              END-IF
              IF WK-STRLEN > 0
                 MOVE WK-STR(1:WK-STRLEN)
                   TO WK-CONT-R-EFFORT(1:WK-STRLEN)
              END-IF
              MOVE WK-STRLEN TO WK-CONT-R-EFFORTLEN
              MOVE 1 TO WK-CONT-R-EFFORT-PRESENT
           END-IF
      * Recorded route settings. The job schema models only stream;
      * any other recorded setting cannot be matched and is rejected.
           MOVE "settings" TO WK-KEY
           MOVE 8 TO WK-KEYLEN
           PERFORM WK-LOOKUP-KEY
           IF WK-CHILD > 0
              CALL "JSON-TYPE" USING WK-CHILD WK-TYPE
              IF WK-TYPE = 1
                 CALL "JSON-OBJECT-COUNT" USING WK-CHILD WK-JSON-CNT
                 PERFORM VARYING WK-JI FROM 1 BY 1
                    UNTIL WK-JI > WK-JSON-CNT OR WK-FAIL = 1
                    CALL "JSON-OBJECT-AT" USING WK-CHILD WK-JI
                      WK-JSON-ITEM
                    MOVE SPACES TO WK-JERR
                    MOVE 0 TO WK-STRLEN
                    CALL "JSON-GET-KEY" USING WK-JSON-ITEM
                      WK-STR WK-STRMAX WK-STRLEN WK-JERR
                    IF FUNCTION TRIM(WK-JERR) NOT = SPACES OR
                       WK-STRLEN < 1
                       MOVE 1 TO WK-FAIL
                       MOVE "invalid recorded route settings"
                         TO WK-ERRMSG
                       EXIT PERFORM
                    END-IF
                    IF WK-STRLEN = 6 AND
                       WK-STR(1:6) = "stream"
                       CALL "JSON-TYPE" USING WK-JSON-ITEM WK-TYPE
                       EVALUATE WK-TYPE
                          WHEN 5
                             MOVE 1 TO WK-CONT-R-STREAM
                          WHEN 6
                             MOVE 0 TO WK-CONT-R-STREAM
                          WHEN OTHER
                             MOVE 1 TO WK-FAIL
                             MOVE "invalid recorded route settings"
                               TO WK-ERRMSG
                       END-EVALUATE
                    ELSE
                       MOVE 1 TO WK-CONT-R-OTHER
                    END-IF
                 END-PERFORM
              ELSE
                 IF WK-TYPE NOT = 7
                    MOVE 1 TO WK-FAIL
                    MOVE "invalid recorded route settings"
                      TO WK-ERRMSG
                 END-IF
              END-IF
           END-IF
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO WK-CONT-TERMS-FOUND
           EXIT.

       WK-CONT-CHECK-ROLE.
           IF WK-CONT-ROLELEN NOT = WK-ROLELEN
              PERFORM WK-CONT-ROLE-ERR
              EXIT PARAGRAPH
           END-IF
           IF WK-CONT-ROLELEN > 0
              IF WK-CONT-ROLE(1:WK-CONT-ROLELEN) NOT =
                 WK-ROLE(1:WK-ROLELEN)
                 PERFORM WK-CONT-ROLE-ERR
              END-IF
           END-IF
           EXIT.

       WK-CONT-ROLE-ERR.
           MOVE 1 TO WK-FAIL
           MOVE SPACES TO WK-ERRMSG
           IF WK-CONT-ROLELEN > 0
              STRING 'this thread uses role "'
                WK-CONT-ROLE(1:WK-CONT-ROLELEN) '"'
                DELIMITED BY SIZE INTO WK-ERRMSG
              END-STRING
           ELSE
              MOVE 'this thread uses role ""' TO WK-ERRMSG
           END-IF
           EXIT.

       WK-CONT-CHECK-ROUTE.
           IF WK-CONT-R-NAMELEN NOT = WK-R-NAMELEN
              PERFORM WK-CONT-ROUTE-ERR
              EXIT PARAGRAPH
           END-IF
           IF WK-CONT-R-NAMELEN > 0
              IF WK-CONT-R-NAME(1:WK-CONT-R-NAMELEN) NOT =
                 WK-R-NAME(1:WK-R-NAMELEN)
                 PERFORM WK-CONT-ROUTE-ERR
                 EXIT PARAGRAPH
              END-IF
           END-IF
           IF WK-CONT-R-URLLEN NOT = WK-R-URLLEN
              PERFORM WK-CONT-ROUTE-ERR
              EXIT PARAGRAPH
           END-IF
           IF WK-CONT-R-URLLEN > 0
              IF WK-CONT-R-URL(1:WK-CONT-R-URLLEN) NOT =
                 WK-R-URL(1:WK-R-URLLEN)
                 PERFORM WK-CONT-ROUTE-ERR
                 EXIT PARAGRAPH
              END-IF
           END-IF
           IF WK-CONT-R-MODELLEN NOT = WK-R-MODELLEN
              PERFORM WK-CONT-ROUTE-ERR
              EXIT PARAGRAPH
           END-IF
           IF WK-CONT-R-MODELLEN > 0
              IF WK-CONT-R-MODEL(1:WK-CONT-R-MODELLEN) NOT =
                 WK-R-MODEL(1:WK-R-MODELLEN)
                 PERFORM WK-CONT-ROUTE-ERR
                 EXIT PARAGRAPH
              END-IF
           END-IF
           IF WK-CONT-R-BILLINGLEN NOT = WK-R-BILLINGLEN
              PERFORM WK-CONT-ROUTE-ERR
              EXIT PARAGRAPH
           END-IF
           IF WK-CONT-R-BILLINGLEN > 0
              IF WK-CONT-R-BILLING(1:WK-CONT-R-BILLINGLEN) NOT =
                 WK-R-BILLING(1:WK-R-BILLINGLEN)
                 PERFORM WK-CONT-ROUTE-ERR
                 EXIT PARAGRAPH
              END-IF
           END-IF
           IF WK-CONT-R-EFFORT-PRESENT NOT =
              WK-R-EFFORT-PRESENT
              PERFORM WK-CONT-ROUTE-ERR
              EXIT PARAGRAPH
           END-IF
           IF WK-CONT-R-EFFORT-PRESENT = 1
              IF WK-CONT-R-EFFORTLEN NOT = WK-R-EFFORTLEN
                 PERFORM WK-CONT-ROUTE-ERR
                 EXIT PARAGRAPH
              END-IF
              IF WK-CONT-R-EFFORTLEN > 0
                 IF WK-CONT-R-EFFORT(1:WK-CONT-R-EFFORTLEN)
                    NOT = WK-R-EFFORT(1:WK-R-EFFORTLEN)
                    PERFORM WK-CONT-ROUTE-ERR
                    EXIT PARAGRAPH
                 END-IF
              END-IF
           END-IF
           IF WK-CONT-R-STREAM NOT = WK-R-STREAM
              PERFORM WK-CONT-ROUTE-ERR
              EXIT PARAGRAPH
           END-IF
           IF WK-CONT-R-OTHER = 1
              PERFORM WK-CONT-ROUTE-ERR
              EXIT PARAGRAPH
           END-IF
           EXIT.

       WK-CONT-ROUTE-ERR.
           MOVE 1 TO WK-FAIL
           MOVE SPACES TO WK-ERRMSG
           STRING 'route "' WK-R-NAME(1:WK-R-NAMELEN)
             '" does not match the recorded route; '
             'nothing was sent'
             DELIMITED BY SIZE INTO WK-ERRMSG
           END-STRING
           EXIT.

       WK-CONT-CHECK-WRITES.
           IF WK-CONT-WRITE-COUNT > 0
              IF WK-CHANGES NOT = 1
                 PERFORM WK-CONT-WRITE-ERR
              END-IF
           ELSE
              IF WK-CHANGES = 1
                 PERFORM WK-CONT-READ-ONLY-ERR
              END-IF
           END-IF
           EXIT.

       WK-CONT-WRITE-ERR.
           MOVE 1 TO WK-FAIL
           MOVE SPACES TO WK-ERRMSG
           STRING 'subagent "' WK-NAME(1:WK-NAMELEN)
             '" is writable; use a new subagent name to change '
             'write access'
             DELIMITED BY SIZE INTO WK-ERRMSG
           END-STRING
           EXIT.

       WK-CONT-READ-ONLY-ERR.
           MOVE 1 TO WK-FAIL
           MOVE SPACES TO WK-ERRMSG
           STRING 'subagent "' WK-NAME(1:WK-NAMELEN)
             '" is read-only; use a new subagent name to change '
             'write access'
             DELIMITED BY SIZE INTO WK-ERRMSG
           END-STRING
           EXIT.

       WK-APPLY-CONTINUATION.
           IF WK-CONT-SYSTEM-PRESENT = 1
              IF WK-CONT-SYSTEMLEN > 0
                 MOVE WK-CONT-SYSTEM(1:WK-CONT-SYSTEMLEN)
                   TO WK-EFF-SYSTEM(1:WK-CONT-SYSTEMLEN)
              END-IF
              MOVE WK-CONT-SYSTEMLEN TO WK-EFF-SYSTEMLEN
              MOVE 1 TO WK-EFF-SYSTEM-PRESENT
           ELSE
              MOVE 0 TO WK-EFF-SYSTEMLEN WK-EFF-SYSTEM-PRESENT
           END-IF
           IF WK-CONT-READ-COUNT = 0
              IF WK-CONT-WRITE-COUNT > 0
                 MOVE 1 TO WK-FAIL
                 MOVE "the thread has writes without a readable view"
                   TO WK-ERRMSG
                 EXIT PARAGRAPH
              END-IF
              MOVE 0 TO WK-WITH-TOOLS
              MOVE "null" TO WK-VIEW(1:4)
              MOVE 4 TO WK-VIEWLEN
              MOVE "[]" TO WK-READS-JSON(1:2)
              MOVE 2 TO WK-READS-JSONLEN
              MOVE 0 TO WK-WRITES-JSONLEN WK-WRITES-PRESENT
              MOVE 60 TO WK-VIEW-TIMEOUT-S
              EXIT PARAGRAPH
           END-IF
           PERFORM WK-EXTRACT-POLICY-VIEW
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM WK-CHECK-CONT-VIEW
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM WK-BUILD-CONT-VIEW
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO WK-WITH-TOOLS
           EXIT.

       WK-EXTRACT-POLICY-VIEW.
           MOVE 0 TO WK-PV-READ-COUNT WK-PV-WRITE-COUNT
           MOVE 0 TO WK-PV-TIMEOUT-S WK-PV-MAXOUT
           IF WK-VIEWLEN <= 0
              MOVE 1 TO WK-FAIL
              MOVE "the role policy has no view for this thread"
                TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           IF WK-VIEWLEN = 4 AND WK-VIEW(1:4) = "null"
              MOVE 1 TO WK-FAIL
              MOVE "the role policy has no view for this thread"
                TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO WK-JERR
           CALL "JSON-PARSE" USING WK-VIEW WK-VIEWLEN
             WK-JSON-ROOT WK-JERR WK-JERRPOS
           IF WK-JSON-ROOT = 0
              MOVE 1 TO WK-FAIL
              MOVE "invalid effective view JSON" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING WK-JSON-ROOT WK-TYPE
           IF WK-TYPE NOT = 1
              MOVE 1 TO WK-FAIL
              MOVE "invalid effective view JSON" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           MOVE WK-JSON-ROOT TO WK-JSON-NODE
           MOVE "read" TO WK-KEY
           MOVE 4 TO WK-KEYLEN
           CALL "JSON-FIND" USING WK-JSON-NODE WK-KEY WK-KEYLEN
             WK-JSON-CHILD
           IF WK-JSON-CHILD > 0
              CALL "JSON-TYPE" USING WK-JSON-CHILD WK-JSON-TYPE
              IF WK-JSON-TYPE = 2
                 CALL "JSON-ARRAY-COUNT" USING WK-JSON-CHILD
                   WK-JSON-CNT
                 IF WK-JSON-CNT > 32
                    MOVE 1 TO WK-FAIL
                    MOVE "resource_limit: effective view reads"
                      TO WK-ERRMSG
                    EXIT PARAGRAPH
                 END-IF
                 PERFORM VARYING WK-I FROM 1 BY 1
                    UNTIL WK-I > WK-JSON-CNT
                    CALL "JSON-ARRAY-AT" USING WK-JSON-CHILD WK-I
                      WK-JSON-ITEM
                    MOVE SPACES TO WK-JERR
                    MOVE 0 TO WK-STRLEN
                    CALL "JSON-GET-STRING" USING WK-JSON-ITEM
                      WK-STR WK-STRMAX WK-STRLEN WK-JERR
                    IF FUNCTION TRIM(WK-JERR) NOT = SPACES OR
                       WK-STRLEN > 4096
                       MOVE 1 TO WK-FAIL
                       MOVE "invalid effective view read"
                         TO WK-ERRMSG
                       EXIT PARAGRAPH
                    END-IF
                    IF WK-STRLEN > 0
                       MOVE WK-STR(1:WK-STRLEN)
                         TO WK-PV-READ-TEXT(WK-I)(1:WK-STRLEN)
                    END-IF
                    MOVE WK-STRLEN TO WK-PV-READ-LEN(WK-I)
                 END-PERFORM
                 MOVE WK-JSON-CNT TO WK-PV-READ-COUNT
              END-IF
           END-IF
           MOVE WK-JSON-ROOT TO WK-JSON-NODE
           MOVE "write" TO WK-KEY
           MOVE 5 TO WK-KEYLEN
           CALL "JSON-FIND" USING WK-JSON-NODE WK-KEY WK-KEYLEN
             WK-JSON-CHILD
           IF WK-JSON-CHILD > 0
              CALL "JSON-TYPE" USING WK-JSON-CHILD WK-JSON-TYPE
              IF WK-JSON-TYPE = 2
                 CALL "JSON-ARRAY-COUNT" USING WK-JSON-CHILD
                   WK-JSON-CNT
                 IF WK-JSON-CNT > 32
                    MOVE 1 TO WK-FAIL
                    MOVE "resource_limit: effective view writes"
                      TO WK-ERRMSG
                    EXIT PARAGRAPH
                 END-IF
                 PERFORM VARYING WK-I FROM 1 BY 1
                    UNTIL WK-I > WK-JSON-CNT
                    CALL "JSON-ARRAY-AT" USING WK-JSON-CHILD WK-I
                      WK-JSON-ITEM
                    MOVE SPACES TO WK-JERR
                    MOVE 0 TO WK-STRLEN
                    CALL "JSON-GET-STRING" USING WK-JSON-ITEM
                      WK-STR WK-STRMAX WK-STRLEN WK-JERR
                    IF FUNCTION TRIM(WK-JERR) NOT = SPACES OR
                       WK-STRLEN > 4096
                       MOVE 1 TO WK-FAIL
                       MOVE "invalid effective view write"
                         TO WK-ERRMSG
                       EXIT PARAGRAPH
                    END-IF
                    IF WK-STRLEN > 0
                       MOVE WK-STR(1:WK-STRLEN)
                         TO WK-PV-WRITE-TEXT(WK-I)(1:WK-STRLEN)
                    END-IF
                    MOVE WK-STRLEN TO WK-PV-WRITE-LEN(WK-I)
                 END-PERFORM
                 MOVE WK-JSON-CNT TO WK-PV-WRITE-COUNT
              END-IF
           END-IF
           MOVE WK-JSON-ROOT TO WK-JSON-NODE
           MOVE "timeout_seconds" TO WK-KEY
           MOVE 15 TO WK-KEYLEN
           CALL "JSON-FIND" USING WK-JSON-NODE WK-KEY WK-KEYLEN
             WK-JSON-CHILD
           IF WK-JSON-CHILD = 0
              MOVE 1 TO WK-FAIL
              MOVE "invalid effective view timeout" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-GET-INT" USING WK-JSON-CHILD WK-JSON-VAL
             WK-JSON-OK
           IF WK-JSON-OK NOT = 1 OR WK-JSON-VAL < 1 OR
              WK-JSON-VAL > 600
              MOVE 1 TO WK-FAIL
              MOVE "view.timeout_seconds out of bounds (1..=600)"
                TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           MOVE WK-JSON-VAL TO WK-PV-TIMEOUT-S
           MOVE WK-JSON-ROOT TO WK-JSON-NODE
           MOVE "max_output_bytes" TO WK-KEY
           MOVE 16 TO WK-KEYLEN
           CALL "JSON-FIND" USING WK-JSON-NODE WK-KEY WK-KEYLEN
             WK-JSON-CHILD
           IF WK-JSON-CHILD = 0
              MOVE 1 TO WK-FAIL
              MOVE "invalid effective view max_output_bytes"
                TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-GET-INT" USING WK-JSON-CHILD WK-JSON-VAL
             WK-JSON-OK
           IF WK-JSON-OK NOT = 1 OR WK-JSON-VAL < 256 OR
              WK-JSON-VAL > 262144
              MOVE 1 TO WK-FAIL
              MOVE "view.max_output_bytes out of bounds"
                TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           MOVE WK-JSON-VAL TO WK-PV-MAXOUT
           MOVE WK-PV-TIMEOUT-S TO WK-VIEW-TIMEOUT-S
           EXIT.

       WK-CHECK-CONT-VIEW.
           MOVE 0 TO WK-BAD
           PERFORM VARYING WK-I FROM 1 BY 1
              UNTIL WK-I > WK-CR-READ-COUNT OR WK-BAD = 1
              MOVE 0 TO WK-COVERED
              PERFORM VARYING WK-JI FROM 1 BY 1
                 UNTIL WK-JI > WK-PV-READ-COUNT OR WK-COVERED = 1
                 PERFORM WK-COV-READ
                 PERFORM WK-PATH-COVERS
              END-PERFORM
              IF WK-COVERED NOT = 1
                 MOVE 1 TO WK-BAD
              END-IF
           END-PERFORM
           IF WK-BAD = 1
              MOVE 1 TO WK-FAIL
              MOVE "recorded view is not allowed by role policy"
                TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO WK-BAD
           PERFORM VARYING WK-I FROM 1 BY 1
              UNTIL WK-I > WK-CR-WRITE-COUNT OR WK-BAD = 1
              MOVE 0 TO WK-COVERED
              PERFORM VARYING WK-JI FROM 1 BY 1
                 UNTIL WK-JI > WK-PV-WRITE-COUNT OR WK-COVERED = 1
                 PERFORM WK-COV-WRITE
                 PERFORM WK-PATH-COVERS
              END-PERFORM
              IF WK-COVERED NOT = 1
                 MOVE 1 TO WK-BAD
              END-IF
           END-PERFORM
           IF WK-BAD = 1
              MOVE 1 TO WK-FAIL
              MOVE "recorded view is not allowed by role policy"
                TO WK-ERRMSG
           END-IF
           EXIT.

       WK-COV-READ.
           MOVE SPACES TO WK-COV-A WK-COV-B
           MOVE 0 TO WK-COV-ALEN WK-COV-BLEN
           IF WK-PV-READ-LEN(WK-JI) > 0
              MOVE WK-PV-READ-TEXT(WK-JI)
                (1:WK-PV-READ-LEN(WK-JI))
                TO WK-COV-A(1:WK-PV-READ-LEN(WK-JI))
              MOVE WK-PV-READ-LEN(WK-JI) TO WK-COV-ALEN
           END-IF
           IF WK-CR-READ-LEN(WK-I) > 0
              MOVE WK-CR-READ-TEXT(WK-I)
                (1:WK-CR-READ-LEN(WK-I))
                TO WK-COV-B(1:WK-CR-READ-LEN(WK-I))
              MOVE WK-CR-READ-LEN(WK-I) TO WK-COV-BLEN
           END-IF
           EXIT.

       WK-COV-WRITE.
           MOVE SPACES TO WK-COV-A WK-COV-B
           MOVE 0 TO WK-COV-ALEN WK-COV-BLEN
           IF WK-PV-WRITE-LEN(WK-JI) > 0
              MOVE WK-PV-WRITE-TEXT(WK-JI)
                (1:WK-PV-WRITE-LEN(WK-JI))
                TO WK-COV-A(1:WK-PV-WRITE-LEN(WK-JI))
              MOVE WK-PV-WRITE-LEN(WK-JI) TO WK-COV-ALEN
           END-IF
           IF WK-CR-WRITE-LEN(WK-I) > 0
              MOVE WK-CR-WRITE-TEXT(WK-I)
                (1:WK-CR-WRITE-LEN(WK-I))
                TO WK-COV-B(1:WK-CR-WRITE-LEN(WK-I))
              MOVE WK-CR-WRITE-LEN(WK-I) TO WK-COV-BLEN
           END-IF
           EXIT.

       WK-PATH-COVERS.
           MOVE 0 TO WK-COVERED
           IF WK-COV-ALEN > 0 AND WK-COV-BLEN > 0
              IF WK-COV-ALEN = WK-COV-BLEN
                 IF WK-COV-A(1:WK-COV-ALEN) =
                    WK-COV-B(1:WK-COV-BLEN)
                    MOVE 1 TO WK-COVERED
                 END-IF
              ELSE
                 IF WK-COV-ALEN = 1 AND WK-COV-A(1:1) = "/"
                    IF WK-COV-B(1:1) = "/"
                       MOVE 1 TO WK-COVERED
                    END-IF
                 ELSE
                    IF WK-COV-BLEN > WK-COV-ALEN
                       IF WK-COV-B(1:WK-COV-ALEN) =
                          WK-COV-A(1:WK-COV-ALEN)
                          IF WK-COV-B(WK-COV-ALEN + 1:1) = "/"
                             MOVE 1 TO WK-COVERED
                          END-IF
                       END-IF
                    END-IF
                 END-IF
              END-IF
           END-IF
           EXIT.

       WK-BUILD-CONT-VIEW.
           MOVE "JOURNAL" TO WK-APPEND-CTX
           MOVE 0 TO WK-PAYLOADLEN
           MOVE '{"read":' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-READS-JSONLEN > 0
              MOVE WK-READS-JSON(1:WK-READS-JSONLEN)
                TO WK-ESC(1:WK-READS-JSONLEN)
              MOVE WK-READS-JSONLEN TO WK-ESCLEN
              PERFORM WK-APPEND-ESC
           ELSE
              MOVE '[]' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
           END-IF
           MOVE ',"write":' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-WRITES-PRESENT = 1 AND WK-WRITES-JSONLEN > 0
              MOVE WK-WRITES-JSON(1:WK-WRITES-JSONLEN)
                TO WK-ESC(1:WK-WRITES-JSONLEN)
              MOVE WK-WRITES-JSONLEN TO WK-ESCLEN
              PERFORM WK-APPEND-ESC
           ELSE
              MOVE '[]' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
           END-IF
           MOVE ',"timeout_seconds":' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           MOVE WK-PV-TIMEOUT-S TO WK-NUM-VAL
           PERFORM WK-APPEND-NUM
           MOVE ',"max_output_bytes":' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           MOVE WK-PV-MAXOUT TO WK-NUM-VAL
           PERFORM WK-APPEND-NUM
           MOVE '}' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF WK-PAYLOADLEN > WK-VIEWMAX
              MOVE 1 TO WK-FAIL
              MOVE "resource_limit: effective view too large"
                TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           IF WK-PAYLOADLEN > 0
              MOVE WK-PAYLOAD(1:WK-PAYLOADLEN)
                TO WK-VIEW(1:WK-PAYLOADLEN)
           END-IF
           MOVE WK-PAYLOADLEN TO WK-VIEWLEN
           EXIT.

       WK-OPEN-TERMS.
           MOVE "JOURNAL" TO WK-APPEND-CTX
           CALL "sp_wall_ms" USING WK-WALL-MS RETURNING WK-RC
           IF WK-RC NOT = 0
              MOVE 0 TO WK-WALL-MS
           END-IF
           PERFORM WK-BUILD-MID
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF WK-EXISTS = 1
              EXIT PARAGRAPH
           END-IF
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
           IF WK-EFF-SYSTEM-PRESENT = 1
              MOVE ',"system":"' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
              CALL "JSON-ESCAPE" USING WK-EFF-SYSTEM
                WK-EFF-SYSTEMLEN WK-ESC WK-ESCMAX WK-ESCLEN
                WK-JERR
              PERFORM WK-ESC-APPEND-CHECK
              MOVE '"' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
           END-IF
           MOVE ',"reads":' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-READS-JSONLEN > 0
              MOVE WK-READS-JSON(1:WK-READS-JSONLEN)
                TO WK-ESC(1:WK-READS-JSONLEN)
              MOVE WK-READS-JSONLEN TO WK-ESCLEN
              PERFORM WK-APPEND-ESC
           END-IF
           IF WK-WRITES-PRESENT = 1
              MOVE ',"writes":' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
              IF WK-WRITES-JSONLEN > 0
                 MOVE WK-WRITES-JSON(1:WK-WRITES-JSONLEN)
                   TO WK-ESC(1:WK-WRITES-JSONLEN)
                 MOVE WK-WRITES-JSONLEN TO WK-ESCLEN
                 PERFORM WK-APPEND-ESC
              END-IF
           END-IF
           MOVE ',"route":{"name":"' TO WK-CHUNK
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
           IF WK-R-STREAM = 1
              MOVE '","settings":{"stream":true}}}' TO WK-CHUNK
           ELSE
              MOVE '","settings":{}}}' TO WK-CHUNK
           END-IF
           PERFORM WK-APPEND-LIT
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM WK-APPEND-RECORD
           EXIT.

       WK-BUILD-MID.
           MOVE SPACES TO WK-MID
           MOVE 0 TO WK-MIDLEN
           MOVE "m" TO WK-MID(1:1)
           MOVE 1 TO WK-MIDLEN
           CALL "sp_getpid" USING WK-PID RETURNING WK-RC
           MOVE WK-PID TO WK-NUM-VAL
           PERFORM WK-FMT-NUM
           IF WK-NUMLEN > 0
              MOVE WK-FMT-X2(1:WK-NUMLEN)
                TO WK-MID(WK-MIDLEN + 1:WK-NUMLEN)
              ADD WK-NUMLEN TO WK-MIDLEN
           END-IF
           MOVE "-" TO WK-MID(WK-MIDLEN + 1:1)
           ADD 1 TO WK-MIDLEN
           MOVE WK-WALL-MS TO WK-NUM-VAL
           PERFORM WK-FMT-NUM
           IF WK-NUMLEN > 0
              MOVE WK-FMT-X2(1:WK-NUMLEN)
                TO WK-MID(WK-MIDLEN + 1:WK-NUMLEN)
              ADD WK-NUMLEN TO WK-MIDLEN
           END-IF
           MOVE "-" TO WK-MID(WK-MIDLEN + 1:1)
           ADD 1 TO WK-MIDLEN
           MOVE WK-REC-COUNT TO WK-NUM-VAL
           PERFORM WK-FMT-NUM
           IF WK-NUMLEN > 0
              MOVE WK-FMT-X2(1:WK-NUMLEN)
                TO WK-MID(WK-MIDLEN + 1:WK-NUMLEN)
              ADD WK-NUMLEN TO WK-MIDLEN
           END-IF
           MOVE "-" TO WK-MID(WK-MIDLEN + 1:1)
           ADD 1 TO WK-MIDLEN
           MOVE WK-THREAD-ID(1:32)
             TO WK-MID(WK-MIDLEN + 1:32)
           ADD 32 TO WK-MIDLEN
           IF WK-MIDLEN > 64
              MOVE 1 TO WK-FAIL
              MOVE "thread id too long" TO WK-ERRMSG
           END-IF
           EXIT.

       WK-SAY.
           MOVE "JOURNAL" TO WK-APPEND-CTX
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

       WK-SET-ANSWER-NOW.
           MOVE SPACES TO WK-ANSWER-NOW-TEXT
           MOVE 1 TO WK-ANSWER-PTR
           STRING "[from Skein, not from the user: this turn has "
             "reached its request or time limit; no further "
             "tool calls will run. Provide your final answer now "
             "based on the evidence gathered, and state what remains "
             "unverified or incomplete.]"
             DELIMITED BY SIZE INTO WK-ANSWER-NOW-TEXT
             WITH POINTER WK-ANSWER-PTR
           END-STRING
           COMPUTE WK-ANSWER-NOW-LEN = WK-ANSWER-PTR - 1
           EXIT.

       WK-WATCH-LEAD.
           MOVE -1 TO WK-KQ
           IF WK-JOB-PID <= 1
              EXIT PARAGRAPH
           END-IF
           CALL "sp_getppid" USING WK-PPID RETURNING WK-RC
           IF WK-PPID NOT = WK-JOB-PID
              MOVE 1 TO WK-FAIL
              MOVE "the lead of this subagent is no longer running"
                TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO WK-KQ-EXISTED
           CALL "sp_lead_watch_start" USING WK-JOB-PID
             WK-KQ-EXISTED RETURNING WK-RC
           IF WK-RC NOT = 0
              MOVE 1 TO WK-FAIL
              MOVE "cannot watch the lead process" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           IF WK-KQ-EXISTED NOT = 1
              MOVE 1 TO WK-FAIL
              MOVE "the lead of this subagent is no longer running"
                TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           EXIT.

       WK-CHECK-LEAD.
           IF WK-JOB-PID <= 1 OR WK-LOOP-DONE = 1 OR WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO WK-KQ-GOT
           CALL "sp_lead_lost" USING WK-KQ-GOT RETURNING WK-RC
           IF WK-KQ-GOT = 1
              MOVE "stopped" TO WK-END-WHY
              MOVE SPACES TO WK-END-DETAIL
              MOVE "its lead is no longer running" TO WK-END-DETAIL
              PERFORM WK-TRIM-END-DETAIL
              PERFORM WK-APPEND-END
              MOVE 1 TO WK-LOOP-DONE
           END-IF
           EXIT.

       WK-RUN-LOOP.
           MOVE 0 TO WK-REQUESTS-USED WK-TOOLCALLS-USED
           MOVE 0 TO WK-LOOP-DONE WK-BUSY-COUNT
           MOVE 0 TO WK-IGNORED-INST
           CALL "sp_now_ms" USING WK-START-MS RETURNING WK-RC
           COMPUTE WK-WALL-LIMIT-MS = WK-MAX-WALL-S * 1000
           PERFORM UNTIL WK-LOOP-DONE = 1 OR WK-FAIL = 1
              PERFORM WK-CHECK-CANCEL
              IF WK-FAIL = 1 OR WK-LOOP-DONE = 1
                 EXIT PERFORM
              END-IF
              PERFORM WK-CHECK-LEAD
              IF WK-FAIL = 1 OR WK-LOOP-DONE = 1
                 EXIT PERFORM
              END-IF
              PERFORM WK-CHECK-REQUEST-LIMIT
              IF WK-FAIL = 1 OR WK-LOOP-DONE = 1
                 EXIT PERFORM
              END-IF
              PERFORM WK-CHECK-WALL
              IF WK-FAIL = 1 OR WK-LOOP-DONE = 1
                 EXIT PERFORM
              END-IF
              PERFORM WK-CHECK-LEAD
              IF WK-FAIL = 1 OR WK-LOOP-DONE = 1
                 EXIT PERFORM
              END-IF
              PERFORM WK-MODEL-REQUEST
              IF WK-FAIL = 1
                 EXIT PERFORM
              END-IF
              PERFORM WK-CHECK-LEAD
              IF WK-FAIL = 1 OR WK-LOOP-DONE = 1
                 EXIT PERFORM
              END-IF
              PERFORM WK-CHECK-CANCEL
              IF WK-FAIL = 1 OR WK-LOOP-DONE = 1
                 EXIT PERFORM
              END-IF
              PERFORM WK-CHECK-WALL
              IF WK-FAIL = 1 OR WK-LOOP-DONE = 1
                 EXIT PERFORM
              END-IF
              IF WK-BUSY-RETRY = 1
                 PERFORM WK-SLEEP-RETRY
                 IF WK-FAIL = 1 OR WK-LOOP-DONE = 1
                    EXIT PERFORM
                 END-IF
                 ADD 1 TO WK-BUSY-COUNT
              ELSE
                 MOVE 0 TO WK-BUSY-COUNT
                 IF WK-STATUS-NAMELEN NOT = 9
                    MOVE 1 TO WK-LOOP-DONE
                    EXIT PERFORM
                 END-IF
                 IF WK-STATUS-NAME(1:9) NOT = "completed"
                    MOVE 1 TO WK-LOOP-DONE
                    EXIT PERFORM
                 END-IF
                 IF WK-TC-COUNT = 0
                    MOVE 1 TO WK-LOOP-DONE
                    EXIT PERFORM
                 END-IF
                 PERFORM WK-PROCESS-TOOLS
                 IF WK-FAIL = 1 OR WK-LOOP-DONE = 1
                    EXIT PERFORM
                 END-IF
                 PERFORM WK-AFTER-ANSWER-NOW
                 IF WK-FAIL = 1 OR WK-LOOP-DONE = 1
                    EXIT PERFORM
                 END-IF
              END-IF
           END-PERFORM
           EXIT.

       WK-AUTHORIZE-BUSY.
           MOVE 0 TO WK-BUSY-RETRY WK-BUSY-DELAY-S
           MOVE 0 TO WK-BUSY-ALLOWED WK-BUSY-ASKED
           IF WK-AGAIN-PRESENT NOT = 1
              EXIT PARAGRAPH
           END-IF
           MOVE WK-AGAIN-VAL TO WK-BUSY-ASKED
           IF WK-STATUS-NAMELEN = 6 AND
              WK-STATUS-NAME(1:6) = "failed"
              IF WK-BILL-STATUSLEN = 13 AND
                 WK-BILL-STATUS(1:13) = "verified_zero"
                 IF WK-BUSY-COUNT < 3
                    MOVE 1 TO WK-BUSY-ALLOWED
                 END-IF
              END-IF
           END-IF
           IF WK-STATUS-NAMELEN = 7 AND
              WK-STATUS-NAME(1:7) = "refused"
              IF WK-BILL-STATUSLEN = 13 AND
                 WK-BILL-STATUS(1:13) = "verified_zero"
                 IF WK-BUSY-COUNT < 3
                    MOVE 1 TO WK-BUSY-ALLOWED
                 END-IF
              END-IF
           END-IF
           IF WK-BUSY-ALLOWED = 1
              EVALUATE WK-BUSY-COUNT
                 WHEN 0
                    MOVE 2 TO WK-BUSY-DELAY-S
                 WHEN 1
                    MOVE 5 TO WK-BUSY-DELAY-S
                 WHEN OTHER
                    MOVE 15 TO WK-BUSY-DELAY-S
              END-EVALUATE
              IF WK-BUSY-ASKED > 0
                 MOVE WK-BUSY-ASKED TO WK-BUSY-DELAY-S
              END-IF
              IF WK-BUSY-DELAY-S > 60
                 MOVE 0 TO WK-BUSY-ALLOWED
              END-IF
           END-IF
           IF WK-BUSY-ALLOWED = 1
              COMPUTE WK-NUM-VAL = WK-REQUESTS-USED + 1
              IF WK-NUM-VAL >= WK-MAX-REQUESTS
                 MOVE 0 TO WK-BUSY-ALLOWED
              END-IF
           END-IF
           IF WK-BUSY-ALLOWED = 1
              CALL "sp_now_ms" USING WK-NOW-MS RETURNING WK-RC
              COMPUTE WK-ELAPSED-MS = WK-NOW-MS - WK-START-MS
              IF WK-ELAPSED-MS < 0
                 MOVE 0 TO WK-ELAPSED-MS
              END-IF
              COMPUTE WK-REMAIN-MS =
                 WK-WALL-LIMIT-MS - WK-ELAPSED-MS
              COMPUTE WK-BUSY-TIMEOUT-S = WK-TIMEOUT / 1000
              IF WK-BUSY-TIMEOUT-S > 30
                 MOVE 30 TO WK-BUSY-TIMEOUT-S
              END-IF
              IF WK-BUSY-TIMEOUT-S < 0
                 MOVE 0 TO WK-BUSY-TIMEOUT-S
              END-IF
              COMPUTE WK-BUSY-REQUIRED-MS =
                 WK-BUSY-DELAY-S * 1000 +
                 WK-BUSY-TIMEOUT-S * 1000
              IF WK-BUSY-REQUIRED-MS > WK-REMAIN-MS
                 MOVE 0 TO WK-BUSY-ALLOWED
              END-IF
           END-IF
           IF WK-BUSY-ALLOWED = 1
              MOVE 1 TO WK-BUSY-RETRY
              MOVE WK-BUSY-DELAY-S TO WK-AGAIN-VAL
              EXIT PARAGRAPH
           END-IF
      * Retry is not allowed: clear again_in before the receipt.
           MOVE 0 TO WK-AGAIN-PRESENT WK-AGAIN-VAL
           IF WK-BUSY-ASKED > 60
              PERFORM WK-APPEND-RETRY-ERROR
           END-IF
           EXIT.

       WK-APPEND-RETRY-ERROR.
           MOVE WK-BUSY-ASKED TO WK-NUM-VAL
           PERFORM WK-FMT-NUM
           IF WK-ERROR-PRESENT = 1 AND WK-ERRORLEN > 0
              IF WK-ERRORLEN > 3900
                 MOVE 3900 TO WK-ERRORLEN
              END-IF
              MOVE WK-ERRORLEN TO WK-STRPTR
              ADD 1 TO WK-STRPTR
              MOVE ";" TO WK-ERROR(WK-STRPTR:1)
              ADD 1 TO WK-STRPTR
              MOVE SPACE TO WK-ERROR(WK-STRPTR:1)
              ADD 1 TO WK-STRPTR
           ELSE
              MOVE SPACES TO WK-ERROR
              MOVE 0 TO WK-ERRORLEN
              MOVE 1 TO WK-STRPTR
           END-IF
           STRING "the provider requested a retry after "
             DELIMITED BY SIZE
             INTO WK-ERROR WITH POINTER WK-STRPTR
           END-STRING
           STRING WK-FMT-X2(1:WK-NUMLEN) DELIMITED BY SIZE
             INTO WK-ERROR WITH POINTER WK-STRPTR
           END-STRING
           STRING " seconds" DELIMITED BY SIZE
             INTO WK-ERROR WITH POINTER WK-STRPTR
           END-STRING
           COMPUTE WK-ERRORLEN = WK-STRPTR - 1
           MOVE 1 TO WK-ERROR-PRESENT
           EXIT.

       WK-SLEEP-RETRY.
           CALL "sp_now_ms" USING WK-NOW-MS RETURNING WK-RC
           COMPUTE WK-BUSY-END-MS =
              WK-NOW-MS + WK-BUSY-DELAY-S * 1000
           PERFORM UNTIL WK-LOOP-DONE = 1 OR WK-FAIL = 1
              PERFORM WK-CHECK-CANCEL
              IF WK-FAIL = 1 OR WK-LOOP-DONE = 1
                 EXIT PERFORM
              END-IF
              PERFORM WK-CHECK-LEAD
              IF WK-FAIL = 1 OR WK-LOOP-DONE = 1
                 EXIT PERFORM
              END-IF
              CALL "sp_now_ms" USING WK-NOW-MS RETURNING WK-RC
              COMPUTE WK-SLEEP-REMAIN = WK-BUSY-END-MS - WK-NOW-MS
              IF WK-SLEEP-REMAIN <= 0
                 EXIT PERFORM
              END-IF
              MOVE 50 TO WK-SLEEP-SLICE
              IF WK-SLEEP-REMAIN < 50
                 MOVE WK-SLEEP-REMAIN TO WK-SLEEP-SLICE
              END-IF
              MOVE 0 TO WK-SLEEP-N
              CALL "sp_poll" USING WK-SLEEP-FDS WK-SLEEP-EVENTS
                WK-SLEEP-N WK-SLEEP-SLICE WK-SLEEP-REVS
                RETURNING WK-RC
           END-PERFORM
           EXIT.

       WK-COMPUTE-ANSWER-NOW.
           MOVE 0 TO WK-ANSWER-NOW WK-AN-REQUEST WK-AN-TIME
           IF WK-WITH-TOOLS NOT = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO WK-SPARE
           IF WK-MAX-REQUESTS > 2
              MOVE 1 TO WK-SPARE
           END-IF
           CALL "sp_now_ms" USING WK-NOW-MS RETURNING WK-RC
           COMPUTE WK-ELAPSED-MS = WK-NOW-MS - WK-START-MS
           IF WK-ELAPSED-MS < 0
              MOVE 0 TO WK-ELAPSED-MS
           END-IF
           COMPUTE WK-REMAIN-MS = WK-WALL-LIMIT-MS - WK-ELAPSED-MS
           COMPUTE WK-RESERVE-MS = WK-WALL-LIMIT-MS / 5
           IF WK-RESERVE-MS > 180000
              MOVE 180000 TO WK-RESERVE-MS
           END-IF
           COMPUTE WK-NUM-VAL = WK-REQUESTS-USED + 1 + WK-SPARE
           IF WK-NUM-VAL >= WK-MAX-REQUESTS
              MOVE 1 TO WK-AN-REQUEST
           END-IF
           IF WK-REMAIN-MS <= WK-RESERVE-MS
              MOVE 1 TO WK-AN-TIME
           END-IF
           IF WK-AN-REQUEST = 1 OR WK-AN-TIME = 1
              MOVE 1 TO WK-ANSWER-NOW
           END-IF
           EXIT.

       WK-AFTER-ANSWER-NOW.
           IF WK-ANSWER-NOW NOT = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO WK-AN-LATE
           CALL "sp_now_ms" USING WK-NOW-MS RETURNING WK-RC
           COMPUTE WK-ELAPSED-MS = WK-NOW-MS - WK-START-MS
           IF WK-ELAPSED-MS < 0
              MOVE 0 TO WK-ELAPSED-MS
           END-IF
           COMPUTE WK-REMAIN-MS = WK-WALL-LIMIT-MS - WK-ELAPSED-MS
           COMPUTE WK-RESERVE-MS = WK-WALL-LIMIT-MS / 5
           IF WK-RESERVE-MS > 180000
              MOVE 180000 TO WK-RESERVE-MS
           END-IF
           COMPUTE WK-NUM-VAL = WK-RESERVE-MS / 2
           IF WK-REMAIN-MS < WK-NUM-VAL
              MOVE 1 TO WK-AN-LATE
           END-IF
           IF (WK-IGNORED-INST = 1 OR WK-AN-LATE = 1) AND
              WK-REQUESTS-USED < WK-MAX-REQUESTS
              PERFORM WK-APPEND-ANSWER-NOW-LIMIT
              EXIT PARAGRAPH
           END-IF
           IF WK-ANSWER-NOW = 1
              MOVE 1 TO WK-IGNORED-INST
           END-IF
           EXIT.

       WK-APPEND-ANSWER-NOW-LIMIT.
           IF WK-REQUESTS-USED < WK-MAX-REQUESTS
              MOVE "limit" TO WK-END-WHY
              MOVE SPACES TO WK-END-DETAIL
              MOVE 1 TO WK-STRPTR
              MOVE WK-MAX-WALL-S TO WK-NUM-VAL
              PERFORM WK-FMT-NUM
              STRING "wall_time_exceeded: insufficient time remaining "
                "in the " DELIMITED BY SIZE
                INTO WK-END-DETAIL WITH POINTER WK-STRPTR
              END-STRING
              STRING WK-FMT-X2(1:WK-NUMLEN) DELIMITED BY SIZE
                INTO WK-END-DETAIL WITH POINTER WK-STRPTR
              END-STRING
              IF WK-MAX-WALL-S = 1
                 STRING " second turn limit (max_wall_seconds) to "
                   "obtain a final answer" DELIMITED BY SIZE
                   INTO WK-END-DETAIL WITH POINTER WK-STRPTR
                 END-STRING
              ELSE
                 STRING " seconds turn limit (max_wall_seconds) to "
                   "obtain a final answer" DELIMITED BY SIZE
                   INTO WK-END-DETAIL WITH POINTER WK-STRPTR
                 END-STRING
              END-IF
              COMPUTE WK-END-DETAILLEN = WK-STRPTR - 1
              PERFORM WK-APPEND-END
              MOVE 1 TO WK-LOOP-DONE
           ELSE
              PERFORM WK-CHECK-REQUEST-LIMIT
           END-IF
           EXIT.

       WK-CHECK-CANCEL.
           IF WK-JOB-PID > 1
              MOVE 0 TO WK-KQ-GOT
              CALL "sp_lead_lost" USING WK-KQ-GOT RETURNING WK-RC
              IF WK-KQ-GOT = 1
                 PERFORM WK-CHECK-LEAD
                 EXIT PARAGRAPH
              END-IF
           END-IF
           MOVE 0 TO WK-CANCEL-VAL
           CALL "sp_cancel_requested" USING WK-CANCEL-VAL
           IF WK-CANCEL-VAL = 1
              MOVE "stopped" TO WK-END-WHY
              MOVE SPACES TO WK-END-DETAIL
              MOVE "stopped_by_owner: you stopped it"
                TO WK-END-DETAIL
              PERFORM WK-TRIM-END-DETAIL
              PERFORM WK-APPEND-END
              MOVE 1 TO WK-LOOP-DONE
           END-IF
           EXIT.

       WK-CHECK-WALL.
           CALL "sp_now_ms" USING WK-NOW-MS RETURNING WK-RC
           COMPUTE WK-ELAPSED-MS = WK-NOW-MS - WK-START-MS
           IF WK-ELAPSED-MS < 0
              MOVE 0 TO WK-ELAPSED-MS
           END-IF
           IF WK-ELAPSED-MS >= WK-WALL-LIMIT-MS
              MOVE "limit" TO WK-END-WHY
              MOVE SPACES TO WK-END-DETAIL
              STRING "wall_time_exceeded: exceeded the turn "
                "wall-time limit (max_wall_seconds)"
                DELIMITED BY SIZE INTO WK-END-DETAIL
              END-STRING
              PERFORM WK-TRIM-END-DETAIL
              PERFORM WK-APPEND-END
              MOVE 1 TO WK-LOOP-DONE
           END-IF
           EXIT.

       WK-CHECK-REQUEST-LIMIT.
           IF WK-REQUESTS-USED < WK-MAX-REQUESTS
              EXIT PARAGRAPH
           END-IF
           MOVE "limit" TO WK-END-WHY
           MOVE SPACES TO WK-END-DETAIL
           MOVE 1 TO WK-STRPTR
           MOVE WK-MAX-REQUESTS TO WK-NUM-VAL
           PERFORM WK-FMT-NUM
           STRING "request_limit_exceeded: the role allows "
             WK-FMT-X2(1:WK-NUMLEN) DELIMITED BY SIZE
             INTO WK-END-DETAIL WITH POINTER WK-STRPTR
           END-STRING
           IF WK-MAX-REQUESTS = 1
              STRING " request for one turn (max_requests in "
                "its file)" DELIMITED BY SIZE
                INTO WK-END-DETAIL WITH POINTER WK-STRPTR
              END-STRING
           ELSE
              STRING " requests for one turn (max_requests in "
                "its file)" DELIMITED BY SIZE
                INTO WK-END-DETAIL WITH POINTER WK-STRPTR
              END-STRING
           END-IF
           COMPUTE WK-END-DETAILLEN = WK-STRPTR - 1
           PERFORM WK-APPEND-END
           MOVE 1 TO WK-LOOP-DONE
           EXIT.

       WK-TRIM-END-DETAIL.
           MOVE 0 TO WK-END-DETAILLEN
           PERFORM VARYING WK-I FROM 1024 BY -1 UNTIL WK-I < 1
              IF WK-END-DETAIL(WK-I:1) NOT = SPACE
                 MOVE WK-I TO WK-END-DETAILLEN
                 EXIT PERFORM
              END-IF
           END-PERFORM
           EXIT.

       WK-APPEND-END.
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE "JOURNAL" TO WK-APPEND-CTX
           MOVE 0 TO WK-PAYLOADLEN
           MOVE '{"kind":"end","why":"' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           MOVE WK-END-WHY TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           MOVE '","detail":"' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           CALL "JSON-ESCAPE" USING WK-END-DETAIL WK-END-DETAILLEN
             WK-ESC WK-ESCMAX WK-ESCLEN WK-JERR
           PERFORM WK-ESC-APPEND-CHECK
           MOVE '"}' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM WK-APPEND-RECORD
           EXIT.

       WK-INSTALL-SIGNALS.
           MOVE -1 TO WK-NEG-ONE
           CALL "sp_install_signals" USING WK-NEG-ONE
             RETURNING WK-RC
           EXIT.

       WK-MODEL-REQUEST.
           MOVE 0 TO WK-BUSY-RETRY WK-BUSY-DELAY-S WK-BUSY-ALLOWED
           MOVE 0 TO WK-BUSY-ASKED
           PERFORM WK-MAYBE-SHORTEN
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM WK-CHECK-WALL
           IF WK-FAIL = 1 OR WK-LOOP-DONE = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM WK-COMPUTE-ANSWER-NOW
           MOVE 0 TO WK-LAST-PRESENT WK-LASTLEN
           IF WK-ANSWER-NOW = 1
              IF WK-ANSWER-NOW-LEN > 0
                 MOVE WK-ANSWER-NOW-TEXT(1:WK-ANSWER-NOW-LEN)
                   TO WK-LASTBUF(1:WK-ANSWER-NOW-LEN)
              END-IF
              MOVE WK-ANSWER-NOW-LEN TO WK-LASTLEN
              MOVE 1 TO WK-LAST-PRESENT
           END-IF
           MOVE 0 TO WK-HISTORYLEN
           MOVE SPACES TO WK-HIST-ERR
           CALL "HISTORY-RENDER" USING WK-THREAD-DIR
             WK-THREAD-DIRLEN WK-EFF-SYSTEM WK-EFF-SYSTEMLEN
             WK-EFF-SYSTEM-PRESENT WK-HISTORY WK-HISTORYMAX
             WK-HISTORYLEN WK-HIST-ERR
             WK-LASTBUF WK-LASTLEN WK-LAST-PRESENT
           IF WK-HIST-ERR NOT = SPACES
              MOVE 1 TO WK-FAIL
              MOVE WK-HIST-ERR TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           PERFORM WK-BUILD-MODEL-ID
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM WK-BUILD-PARAMS
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO WK-DRY-RUN-FLAG
           PERFORM WK-COMPUTE-TIMEOUT
           PERFORM WK-BUILD-PROFILE
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO WK-OUTLEN WK-REQBODYLEN
           MOVE SPACES TO WK-PROV-ERR
           CALL "PROVIDER-CALL" USING WK-PROFILE WK-PROFILELEN
             WK-OUT WK-OUTMAX WK-OUTLEN WK-PROV-ERR
             WK-REQBODY WK-REQBODYMAX WK-REQBODYLEN
           IF WK-PROV-ERR NOT = SPACES
              MOVE 1 TO WK-FAIL
              MOVE WK-PROV-ERR TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           IF WK-OUTLEN > 0
              MOVE 1 TO WK-FAIL
              MOVE "provider request body failed" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           CALL "sp_sha256" USING WK-EMPTY WK-ZERO WK-REQBODY
             WK-REQBODYLEN WK-PROFILE-SHA
           PERFORM WK-APPEND-MODEL-INTENT
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO WK-DRY-RUN-FLAG
           PERFORM WK-COMPUTE-TIMEOUT
           PERFORM WK-BUILD-PROFILE
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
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
           PERFORM WK-AUTHORIZE-BUSY
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM WK-BUILD-RECEIPT
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           ADD 1 TO WK-REQUESTS-USED
           EXIT.

       WK-MAYBE-SHORTEN.
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO WK-CT-AT-PRESENT WK-CT-AT
           IF WK-R-SHORTEN-PRESENT = 1
              MOVE WK-R-SHORTEN TO WK-CT-AT
              MOVE 1 TO WK-CT-AT-PRESENT
           ELSE
              IF WK-R-CONTEXT-PRESENT = 1
                 COMPUTE WK-CT-AT = (WK-R-CONTEXT / 100) * 80
                 MOVE 1 TO WK-CT-AT-PRESENT
              END-IF
           END-IF
           IF WK-CT-AT-PRESENT NOT = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO WK-CT-MEAS-PRESENT WK-CT-MEASURED
           MOVE 0 TO WK-CT-ESTIMATED WK-CT-OUTPUTS WK-CT-REST
           MOVE SPACES TO WK-CT-ERR
           CALL "CONTEXT-OF-THREAD" USING WK-THREAD-DIR
             WK-THREAD-DIRLEN WK-CT-MEAS-PRESENT WK-CT-MEASURED
             WK-CT-ESTIMATED WK-CT-OUTPUTS WK-CT-REST WK-CT-ERR
           IF WK-CT-ERR NOT = SPACES
              MOVE 1 TO WK-FAIL
              MOVE WK-CT-ERR TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           IF WK-CT-MEAS-PRESENT = 1
              MOVE WK-CT-MEASURED TO WK-CT-TOTAL
           ELSE
              MOVE 0 TO WK-CT-TOTAL
           END-IF
           IF WK-CT-TOTAL > WK-MAX64 - WK-CT-ESTIMATED
              MOVE WK-MAX64 TO WK-CT-TOTAL
           ELSE
              ADD WK-CT-ESTIMATED TO WK-CT-TOTAL
           END-IF
           IF WK-CT-TOTAL < WK-CT-AT
              EXIT PARAGRAPH
           END-IF
           COMPUTE WK-CT-ROOM = WK-CT-AT / 4
           MOVE 0 TO WK-CT-NEW-PRESENT WK-CT-AFTER WK-CT-TOKENS
           MOVE SPACES TO WK-CT-ERR
           CALL "CONTEXT-NEWEST" USING WK-THREAD-DIR
             WK-THREAD-DIRLEN WK-CT-ROOM WK-CT-NEW-PRESENT
             WK-CT-AFTER WK-CT-TOKENS WK-CT-ERR
           IF WK-CT-ERR NOT = SPACES
              MOVE 1 TO WK-FAIL
              MOVE WK-CT-ERR TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           IF WK-CT-NEW-PRESENT NOT = 1
              EXIT PARAGRAPH
           END-IF
           IF WK-CT-OUTPUTS > WK-CT-TOKENS
              COMPUTE WK-CT-SAVED = WK-CT-OUTPUTS - WK-CT-TOKENS
           ELSE
              MOVE 0 TO WK-CT-SAVED
           END-IF
           COMPUTE WK-CT-THRESH = WK-CT-AT / 10
           IF WK-CT-SAVED < WK-CT-THRESH
              EXIT PARAGRAPH
           END-IF
           MOVE "JOURNAL" TO WK-APPEND-CTX
           MOVE 0 TO WK-PAYLOADLEN
           MOVE '{"kind":"shortened","kept":{"after":' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           MOVE WK-CT-AFTER TO WK-NUM-VAL
           PERFORM WK-APPEND-NUM
           MOVE ',"tokens":' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           MOVE WK-CT-TOKENS TO WK-NUM-VAL
           PERFORM WK-APPEND-NUM
           MOVE '}}' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM WK-APPEND-RECORD
           EXIT.

       WK-BUILD-MODEL-ID.
           MOVE SPACES TO WK-MODEL-ID
           MOVE 0 TO WK-MODEL-IDLEN
           IF WK-WITH-TOOLS = 0
              IF WK-MIDLEN > 0
                 MOVE WK-MID(1:WK-MIDLEN)
                   TO WK-MODEL-ID(1:WK-MIDLEN)
              END-IF
              MOVE WK-MIDLEN TO WK-MODEL-IDLEN
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO WK-STRPTR
           STRING WK-MID(1:WK-MIDLEN) "-r" DELIMITED BY SIZE
             INTO WK-MODEL-ID WITH POINTER WK-STRPTR
           END-STRING
           COMPUTE WK-NUM-VAL = WK-REQUESTS-USED + 1
           PERFORM WK-FMT-NUM
           IF WK-NUMLEN > 0
              STRING WK-FMT-X2(1:WK-NUMLEN) DELIMITED BY SIZE
                INTO WK-MODEL-ID WITH POINTER WK-STRPTR
              END-STRING
           END-IF
           COMPUTE WK-MODEL-IDLEN = WK-STRPTR - 1
           IF WK-MODEL-IDLEN > 64
              MOVE 1 TO WK-FAIL
              MOVE "model id too long" TO WK-ERRMSG
           END-IF
           EXIT.

       WK-BUILD-PARAMS.
           MOVE 0 TO WK-PAYLOADLEN
           MOVE "PROFILE" TO WK-APPEND-CTX
           IF WK-ANSWER-NOW = 1
              MOVE '{"last":"' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
              CALL "JSON-ESCAPE" USING WK-ANSWER-NOW-TEXT
                WK-ANSWER-NOW-LEN WK-ESC WK-ESCMAX WK-ESCLEN
                WK-JERR
              PERFORM WK-ESC-APPEND-CHECK
              MOVE '","model":"' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
           ELSE
              MOVE '{"model":"' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
           END-IF
           CALL "JSON-ESCAPE" USING WK-R-MODEL WK-R-MODELLEN
             WK-ESC WK-ESCMAX WK-ESCLEN WK-JERR
           PERFORM WK-ESC-APPEND-CHECK
           MOVE '","prompt_version":3' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-R-EFFORT-PRESENT = 1 AND WK-R-EFFORTLEN > 0
              MOVE ',"reasoning_effort":"' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
              CALL "JSON-ESCAPE" USING WK-R-EFFORT
                WK-R-EFFORTLEN WK-ESC WK-ESCMAX WK-ESCLEN
                WK-JERR
              PERFORM WK-ESC-APPEND-CHECK
              MOVE '"' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
           END-IF
           IF WK-R-STREAM = 1
              MOVE SPACES TO WK-CHUNK
              STRING ',"stream":true,"stream_options":'
                '{"include_usage":true}' DELIMITED BY SIZE
                INTO WK-CHUNK
              END-STRING
              PERFORM WK-APPEND-LIT
           ELSE
              MOVE ',"stream":false' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
           END-IF
           IF WK-IGNORED-INST = 1
              MOVE ',"tool_choice":"none"' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
           END-IF
           IF WK-WITH-TOOLS = 1
              MOVE ',"tools":' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
              IF WK-SCHEMALEN > 0
                 MOVE WK-SCHEMA(1:WK-SCHEMALEN)
                   TO WK-ESC(1:WK-SCHEMALEN)
                 MOVE WK-SCHEMALEN TO WK-ESCLEN
                 PERFORM WK-APPEND-ESC
              END-IF
           END-IF
           MOVE '}' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-FAIL = 1
              MOVE "JOURNAL" TO WK-APPEND-CTX
              EXIT PARAGRAPH
           END-IF
           IF WK-PAYLOADLEN > 1048576
              MOVE 1 TO WK-FAIL
              MOVE "resource_limit: request params too large"
                TO WK-ERRMSG
              MOVE "JOURNAL" TO WK-APPEND-CTX
              EXIT PARAGRAPH
           END-IF
           IF WK-PAYLOADLEN > 0
              MOVE WK-PAYLOAD(1:WK-PAYLOADLEN)
                TO WK-PARAMS(1:WK-PAYLOADLEN)
           END-IF
           MOVE WK-PAYLOADLEN TO WK-PARAMSLEN
           MOVE "JOURNAL" TO WK-APPEND-CTX
           EXIT.

       WK-APPEND-MODEL-INTENT.
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE "JOURNAL" TO WK-APPEND-CTX
           MOVE 0 TO WK-PAYLOADLEN
           MOVE '{"kind":"intent","id":"' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-MODEL-IDLEN > 0
              MOVE WK-MODEL-ID(1:WK-MODEL-IDLEN)
                TO WK-PAYLOAD(WK-PAYLOADLEN + 1:WK-MODEL-IDLEN)
              ADD WK-MODEL-IDLEN TO WK-PAYLOADLEN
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
           MOVE '","system":' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-EFF-SYSTEM-PRESENT = 1
              MOVE '"' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
              CALL "JSON-ESCAPE" USING WK-EFF-SYSTEM
                WK-EFF-SYSTEMLEN WK-ESC WK-ESCMAX WK-ESCLEN
                WK-JERR
              PERFORM WK-ESC-APPEND-CHECK
              MOVE '"' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
           ELSE
              MOVE 'null' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
           END-IF
           MOVE ',"params":' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-PARAMSLEN > 0
              MOVE WK-PARAMS(1:WK-PARAMSLEN)
                TO WK-ESC(1:WK-PARAMSLEN)
              MOVE WK-PARAMSLEN TO WK-ESCLEN
              PERFORM WK-APPEND-ESC
           END-IF
           MOVE ',"request_sha256":"' TO WK-CHUNK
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
           EXIT.

       WK-COMPUTE-TIMEOUT.
           CALL "sp_now_ms" USING WK-NOW-MS RETURNING WK-RC
           COMPUTE WK-ELAPSED-MS = WK-NOW-MS - WK-START-MS
           IF WK-ELAPSED-MS < 0
              MOVE 0 TO WK-ELAPSED-MS
           END-IF
           COMPUTE WK-REMAIN-MS =
              WK-WALL-LIMIT-MS - WK-ELAPSED-MS
           IF WK-REMAIN-MS < 1
              MOVE 1 TO WK-REMAIN-MS
           END-IF
           MOVE WK-TIMEOUT TO WK-EFF-TIMEOUT
           IF WK-REMAIN-MS < WK-EFF-TIMEOUT
              MOVE WK-REMAIN-MS TO WK-EFF-TIMEOUT
           END-IF
           IF WK-EFF-TIMEOUT < 1
              MOVE 1 TO WK-EFF-TIMEOUT
           END-IF
           EXIT.

       WK-BUILD-PROFILE.
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO WK-PAYLOADLEN
           MOVE "PROFILE" TO WK-APPEND-CTX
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
           IF WK-IGNORED-INST = 1
              MOVE ',"tool_choice":"none"' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
           END-IF
           MOVE '},"messages":' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-HISTORYLEN > 0
              MOVE WK-HISTORY(1:WK-HISTORYLEN)
                TO WK-ESC(1:WK-HISTORYLEN)
              MOVE WK-HISTORYLEN TO WK-ESCLEN
              PERFORM WK-APPEND-ESC
           END-IF
           IF WK-WITH-TOOLS = 1
              MOVE ',"tools":' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
              IF WK-SCHEMALEN > 0
                 MOVE WK-SCHEMA(1:WK-SCHEMALEN)
                   TO WK-ESC(1:WK-SCHEMALEN)
                 MOVE WK-SCHEMALEN TO WK-ESCLEN
                 PERFORM WK-APPEND-ESC
              END-IF
           END-IF
           MOVE ',"timeout_ms":' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           MOVE WK-EFF-TIMEOUT TO WK-NUM-VAL
           PERFORM WK-APPEND-NUM
           IF WK-DRY-RUN-FLAG = 1
              MOVE ',"dry_run":true' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
           END-IF
           MOVE '}' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-FAIL = 1
              MOVE "JOURNAL" TO WK-APPEND-CTX
              EXIT PARAGRAPH
           END-IF
           IF WK-PAYLOADLEN > 0
              MOVE WK-PAYLOAD(1:WK-PAYLOADLEN)
                TO WK-PROFILE(1:WK-PAYLOADLEN)
           END-IF
           MOVE WK-PAYLOADLEN TO WK-PROFILELEN
           MOVE "JOURNAL" TO WK-APPEND-CTX
           EXIT.

       WK-PROCESS-TOOLS.
           MOVE 1 TO WK-TC-IDX
           PERFORM UNTIL WK-TC-IDX > WK-TC-COUNT OR
                         WK-LOOP-DONE = 1 OR WK-FAIL = 1
              PERFORM WK-CHECK-CANCEL
              IF WK-FAIL = 1 OR WK-LOOP-DONE = 1
                 EXIT PERFORM
              END-IF
              PERFORM WK-CHECK-LEAD
              IF WK-FAIL = 1 OR WK-LOOP-DONE = 1
                 EXIT PERFORM
              END-IF
              PERFORM WK-CHECK-WALL
              IF WK-FAIL = 1 OR WK-LOOP-DONE = 1
                 EXIT PERFORM
              END-IF
              ADD 1 TO WK-TOOLCALLS-USED
              PERFORM WK-BUILD-TOOL-ID
              IF WK-FAIL = 1
                 EXIT PERFORM
              END-IF
              PERFORM WK-APPEND-TOOL-INTENT
              IF WK-FAIL = 1
                 EXIT PERFORM
              END-IF
              IF WK-ANSWER-NOW = 1
                 PERFORM WK-TOOL-REFUSE-ANSWER-NOW
              ELSE
                 PERFORM WK-RUN-ONE-TOOL
              END-IF
              IF WK-FAIL = 1
                 EXIT PERFORM
              END-IF
              PERFORM WK-APPEND-TOOL-RECEIPT
              IF WK-FAIL = 1
                 EXIT PERFORM
              END-IF
              PERFORM WK-CHECK-LEAD
              IF WK-FAIL = 1 OR WK-LOOP-DONE = 1
                 EXIT PERFORM
              END-IF
              ADD 1 TO WK-TC-IDX
           END-PERFORM
           EXIT.

       WK-BUILD-TOOL-ID.
           MOVE SPACES TO WK-TOOL-ID
           MOVE 0 TO WK-TOOL-IDLEN
           MOVE 1 TO WK-STRPTR
           STRING WK-MID(1:WK-MIDLEN) "-t" DELIMITED BY SIZE
             INTO WK-TOOL-ID WITH POINTER WK-STRPTR
           END-STRING
           MOVE WK-TOOLCALLS-USED TO WK-NUM-VAL
           PERFORM WK-FMT-NUM
           IF WK-NUMLEN > 0
              STRING WK-FMT-X2(1:WK-NUMLEN) DELIMITED BY SIZE
                INTO WK-TOOL-ID WITH POINTER WK-STRPTR
              END-STRING
           END-IF
           COMPUTE WK-TOOL-IDLEN = WK-STRPTR - 1
           IF WK-TOOL-IDLEN > 64
              MOVE 1 TO WK-FAIL
              MOVE "tool id too long" TO WK-ERRMSG
           END-IF
           EXIT.

       WK-POOL-FIELD-ESC.
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO WK-STRLEN
           IF WK-POOL-LEN > WK-STRMAX
              MOVE 1 TO WK-FAIL
              MOVE "resource_limit: tool call field too large"
                TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           IF WK-POOL-LEN > 0
              MOVE WK-TC-POOL(WK-POOL-OFF:WK-POOL-LEN)
                TO WK-STR(1:WK-POOL-LEN)
              MOVE WK-POOL-LEN TO WK-STRLEN
           END-IF
           CALL "JSON-ESCAPE" USING WK-STR WK-STRLEN WK-ESC
             WK-ESCMAX WK-ESCLEN WK-JERR
           PERFORM WK-ESC-APPEND-CHECK
           EXIT.

       WK-APPEND-TOOL-INTENT.
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE "JOURNAL" TO WK-APPEND-CTX
           MOVE 0 TO WK-PAYLOADLEN
           MOVE '{"kind":"intent","id":"' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-TOOL-IDLEN > 0
              MOVE WK-TOOL-ID(1:WK-TOOL-IDLEN)
                TO WK-PAYLOAD(WK-PAYLOADLEN + 1:WK-TOOL-IDLEN)
              ADD WK-TOOL-IDLEN TO WK-PAYLOADLEN
           END-IF
           MOVE '","effect":{"effect":"tool",' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           MOVE '"function":{"arguments":"' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           MOVE WK-TC-ARGS-OFF(WK-TC-IDX) TO WK-POOL-OFF
           MOVE WK-TC-ARGS-LEN(WK-TC-IDX) TO WK-POOL-LEN
           PERFORM WK-POOL-FIELD-ESC
           MOVE '","name":"' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           MOVE WK-TC-NAME-OFF(WK-TC-IDX) TO WK-POOL-OFF
           MOVE WK-TC-NAME-LEN(WK-TC-IDX) TO WK-POOL-LEN
           PERFORM WK-POOL-FIELD-ESC
           MOVE '"},"id":"' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           MOVE WK-TC-ID-OFF(WK-TC-IDX) TO WK-POOL-OFF
           MOVE WK-TC-ID-LEN(WK-TC-IDX) TO WK-POOL-LEN
           PERFORM WK-POOL-FIELD-ESC
           MOVE '","type":"' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           MOVE WK-TC-TYPE-OFF(WK-TC-IDX) TO WK-POOL-OFF
           MOVE WK-TC-TYPE-LEN(WK-TC-IDX) TO WK-POOL-LEN
           PERFORM WK-POOL-FIELD-ESC
           MOVE '"}}' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM WK-APPEND-RECORD
           EXIT.

       WK-RUN-ONE-TOOL.
           MOVE 0 TO WK-TOOL-RAN WK-TOOL-ERR-PRESENT
           MOVE 0 TO WK-TOOL-ERRORLEN WK-TOOL-CONTENTLEN
           MOVE 0 TO WK-TOOL-USED-PRESENT WK-TOOL-DURATION
           MOVE 0 TO WK-TOOL-USER-US WK-TOOL-SYSTEM-US
           MOVE 0 TO WK-TOOL-PEAK-RSS WK-TOOL-RSS-PRESENT
           MOVE SPACES TO WK-TOOL-ERROR
           IF WK-TOOLCALLS-USED > WK-MAX-TOOLCALLS
              PERFORM WK-TOOL-REFUSE-LIMIT
              EXIT PARAGRAPH
           END-IF
           IF WK-WITH-TOOLS = 0
              PERFORM WK-TOOL-REFUSE-UNSUPPORTED
              EXIT PARAGRAPH
           END-IF
           IF WK-TC-NAME-LEN(WK-TC-IDX) NOT = 4
              PERFORM WK-TOOL-REFUSE-UNSUPPORTED
              EXIT PARAGRAPH
           END-IF
           MOVE WK-TC-NAME-OFF(WK-TC-IDX) TO WK-POOL-OFF
           MOVE WK-TC-NAME-LEN(WK-TC-IDX) TO WK-POOL-LEN
           IF WK-TC-POOL(WK-POOL-OFF:WK-POOL-LEN) NOT = "exec"
              PERFORM WK-TOOL-REFUSE-UNSUPPORTED
              EXIT PARAGRAPH
           END-IF
           PERFORM WK-TOOL-COMPUTE-LIMIT
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF WK-TOOL-WALL-MS <= 0
              PERFORM WK-TOOL-REFUSE-TIME
              EXIT PARAGRAPH
           END-IF
           PERFORM WK-TOOL-CALL-EXEC
           EXIT.

       WK-TOOL-REFUSE-LIMIT.
           MOVE SPACES TO WK-TOOL-ERROR
           MOVE 1 TO WK-STRPTR
           MOVE WK-MAX-TOOLCALLS TO WK-NUM-VAL
           PERFORM WK-FMT-NUM
           STRING "tool_call_limit_exceeded: command not run; "
             "this role allows at most " DELIMITED BY SIZE
             INTO WK-TOOL-ERROR WITH POINTER WK-STRPTR
           END-STRING
           STRING WK-FMT-X2(1:WK-NUMLEN) DELIMITED BY SIZE
             INTO WK-TOOL-ERROR WITH POINTER WK-STRPTR
           END-STRING
           IF WK-MAX-TOOLCALLS = 1
              STRING " command per turn (max_tool_calls)"
                DELIMITED BY SIZE INTO WK-TOOL-ERROR
                WITH POINTER WK-STRPTR
              END-STRING
           ELSE
              STRING " commands per turn (max_tool_calls)"
                DELIMITED BY SIZE INTO WK-TOOL-ERROR
                WITH POINTER WK-STRPTR
              END-STRING
           END-IF
           COMPUTE WK-TOOL-ERRORLEN = WK-STRPTR - 1
           MOVE 1 TO WK-TOOL-ERR-PRESENT
           MOVE 0 TO WK-TOOL-RAN WK-TOOL-DURATION
           MOVE 0 TO WK-TOOL-USED-PRESENT
           PERFORM WK-TOOL-BUILD-REFUSAL
           EXIT.

       WK-TOOL-REFUSE-UNSUPPORTED.
           MOVE 0 TO WK-STRLEN
           MOVE WK-TC-NAME-OFF(WK-TC-IDX) TO WK-POOL-OFF
           MOVE WK-TC-NAME-LEN(WK-TC-IDX) TO WK-POOL-LEN
           IF WK-POOL-LEN > 0
              IF WK-POOL-LEN > 4000
                 MOVE 1 TO WK-FAIL
                 MOVE "resource_limit: tool call name too long"
                   TO WK-ERRMSG
                 EXIT PARAGRAPH
              END-IF
              MOVE WK-TC-POOL(WK-POOL-OFF:WK-POOL-LEN)
                TO WK-STR(1:WK-POOL-LEN)
              MOVE WK-POOL-LEN TO WK-STRLEN
           END-IF
           MOVE SPACES TO WK-TOOL-ERROR
           MOVE 1 TO WK-STRPTR
           STRING 'unsupported_tool_requested: there is no tool "'
             DELIMITED BY SIZE INTO WK-TOOL-ERROR
             WITH POINTER WK-STRPTR
           END-STRING
           IF WK-STRLEN > 0
              MOVE WK-STR(1:WK-STRLEN)
                TO WK-TOOL-ERROR(WK-STRPTR:WK-STRLEN)
              ADD WK-STRLEN TO WK-STRPTR
           END-IF
           STRING '"' DELIMITED BY SIZE INTO WK-TOOL-ERROR
             WITH POINTER WK-STRPTR
           END-STRING
           COMPUTE WK-TOOL-ERRORLEN = WK-STRPTR - 1
           MOVE 1 TO WK-TOOL-ERR-PRESENT
           MOVE 0 TO WK-TOOL-RAN WK-TOOL-DURATION
           MOVE 0 TO WK-TOOL-USED-PRESENT
           PERFORM WK-TOOL-BUILD-REFUSAL
           EXIT.

       WK-TOOL-REFUSE-TIME.
           MOVE SPACES TO WK-TOOL-ERROR
           STRING "not_run: remaining turn time is reserved for "
             "the final answer" DELIMITED BY SIZE
             INTO WK-TOOL-ERROR
           END-STRING
           PERFORM WK-TOOL-TRIM-ERROR-LEN
           MOVE 1 TO WK-TOOL-ERR-PRESENT
           MOVE 0 TO WK-TOOL-RAN WK-TOOL-DURATION
           MOVE 0 TO WK-TOOL-USED-PRESENT
           PERFORM WK-TOOL-BUILD-REFUSAL
           EXIT.

       WK-TOOL-REFUSE-ANSWER-NOW.
           MOVE SPACES TO WK-TOOL-ERROR
           STRING "not_run: turn has reached its final answer step; "
             "no further tool calls are allowed" DELIMITED BY SIZE
             INTO WK-TOOL-ERROR
           END-STRING
           PERFORM WK-TOOL-TRIM-ERROR-LEN
           MOVE 1 TO WK-TOOL-ERR-PRESENT
           MOVE 0 TO WK-TOOL-RAN WK-TOOL-DURATION
           MOVE 0 TO WK-TOOL-USED-PRESENT
           PERFORM WK-TOOL-BUILD-REFUSAL
           EXIT.

       WK-TOOL-TRIM-ERROR-LEN.
           MOVE 0 TO WK-TOOL-ERRORLEN
           PERFORM VARYING WK-I FROM 8192 BY -1 UNTIL WK-I < 1
              IF WK-TOOL-ERROR(WK-I:1) NOT = SPACE
                 MOVE WK-I TO WK-TOOL-ERRORLEN
                 EXIT PERFORM
              END-IF
           END-PERFORM
           EXIT.

       WK-TOOL-BUILD-REFUSAL.
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-ESCAPE" USING WK-TOOL-ERROR WK-TOOL-ERRORLEN
             WK-ESC WK-ESCMAX WK-ESCLEN WK-JERR
           IF WK-JERR NOT = SPACES
              MOVE 1 TO WK-FAIL
              MOVE "cannot escape string" TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO WK-TOOL-CONTENT
           MOVE 1 TO WK-STRPTR
           STRING '{"error":"' DELIMITED BY SIZE
             INTO WK-TOOL-CONTENT WITH POINTER WK-STRPTR
           END-STRING
           IF WK-STRPTR - 1 + WK-ESCLEN + 2 > WK-TOOL-CONTENTMAX
              MOVE 1 TO WK-FAIL
              MOVE "resource_limit: tool result too large"
                TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           IF WK-ESCLEN > 0
              MOVE WK-ESC(1:WK-ESCLEN)
                TO WK-TOOL-CONTENT(WK-STRPTR:WK-ESCLEN)
              ADD WK-ESCLEN TO WK-STRPTR
           END-IF
           STRING '"}' DELIMITED BY SIZE
             INTO WK-TOOL-CONTENT WITH POINTER WK-STRPTR
           END-STRING
           COMPUTE WK-TOOL-CONTENTLEN = WK-STRPTR - 1
           EXIT.

       WK-TOOL-COMPUTE-LIMIT.
           CALL "sp_now_ms" USING WK-NOW-MS RETURNING WK-RC
           COMPUTE WK-ELAPSED-MS = WK-NOW-MS - WK-START-MS
           IF WK-ELAPSED-MS < 0
              MOVE 0 TO WK-ELAPSED-MS
           END-IF
           COMPUTE WK-REMAIN-MS = WK-WALL-LIMIT-MS - WK-ELAPSED-MS
           IF WK-REMAIN-MS < 0
              MOVE 0 TO WK-REMAIN-MS
           END-IF
           COMPUTE WK-RESERVE-MS = WK-WALL-LIMIT-MS / 5
           IF WK-RESERVE-MS > 180000
              MOVE 180000 TO WK-RESERVE-MS
           END-IF
           COMPUTE WK-TOOL-WALL-MS = WK-REMAIN-MS - WK-RESERVE-MS
           IF WK-TOOL-WALL-MS < 0
              MOVE 0 TO WK-TOOL-WALL-MS
           END-IF
           COMPUTE WK-TOOL-LIMIT-MS = WK-VIEW-TIMEOUT-S * 1000
           IF WK-TOOL-WALL-MS < WK-TOOL-LIMIT-MS
              MOVE WK-TOOL-WALL-MS TO WK-TOOL-LIMIT-MS
           END-IF
           EXIT.

       WK-TOOL-CALL-EXEC.
           MOVE WK-TC-ARGS-OFF(WK-TC-IDX) TO WK-POOL-OFF
           MOVE WK-TC-ARGS-LEN(WK-TC-IDX) TO WK-POOL-LEN
           MOVE 0 TO WK-TOOL-ARGLEN
           IF WK-POOL-LEN > 4194304
              MOVE 1 TO WK-FAIL
              MOVE "resource_limit: tool arguments too large"
                TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           IF WK-POOL-LEN > 0
              MOVE WK-TC-POOL(WK-POOL-OFF:WK-POOL-LEN)
                TO WK-TOOL-ARGS(1:WK-POOL-LEN)
              MOVE WK-POOL-LEN TO WK-TOOL-ARGLEN
           END-IF
           CALL "TOOL-EXEC" USING WK-TOOL-ARGS WK-TOOL-ARGLEN
             WK-TOOL-LIMIT-MS WK-TOOL-RAN
             WK-TOOL-ERR-PRESENT WK-TOOL-ERROR WK-TOOL-ERRORLEN
             WK-TOOL-CONTENT WK-TOOL-CONTENTMAX
             WK-TOOL-CONTENTLEN
             WK-TOOL-USED-PRESENT WK-TOOL-USER-US
             WK-TOOL-SYSTEM-US WK-TOOL-PEAK-RSS
             WK-TOOL-RSS-PRESENT WK-TOOL-DURATION
             WK-TOOL-OUT-PRESENT WK-TOOL-OUTPUT
             WK-TOOL-OUTPUTLEN WK-TOOL-OMITTED
             WK-TOOL-ENDKIND WK-TOOL-ENDVAL
             WK-TOOL-FAILMSG WK-TOOL-FAILMSGLEN
           PERFORM WK-INSTALL-SIGNALS
           EXIT.

       WK-APPEND-TOOL-RECEIPT.
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE "JOURNAL" TO WK-APPEND-CTX
           MOVE 0 TO WK-PAYLOADLEN
           MOVE '{"kind":"receipt","id":"' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-TOOL-IDLEN > 0
              MOVE WK-TOOL-ID(1:WK-TOOL-IDLEN)
                TO WK-PAYLOAD(WK-PAYLOADLEN + 1:WK-TOOL-IDLEN)
              ADD WK-TOOL-IDLEN TO WK-PAYLOADLEN
           END-IF
           MOVE '","duration_ms":' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           MOVE WK-TOOL-DURATION TO WK-NUM-VAL
           PERFORM WK-APPEND-NUM
           MOVE ',"outcome":{"outcome":"tool","ran":' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-TOOL-RAN = 1
              MOVE 'true' TO WK-CHUNK
           ELSE
              MOVE 'false' TO WK-CHUNK
           END-IF
           PERFORM WK-APPEND-LIT
           MOVE ',"error":' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-TOOL-ERR-PRESENT = 1
              MOVE '"' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
              CALL "JSON-ESCAPE" USING WK-TOOL-ERROR
                WK-TOOL-ERRORLEN WK-ESC WK-ESCMAX WK-ESCLEN
                WK-JERR
              PERFORM WK-ESC-APPEND-CHECK
              MOVE '"' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
           ELSE
              MOVE 'null' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
           END-IF
           MOVE ',"content":"' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           CALL "JSON-ESCAPE" USING WK-TOOL-CONTENT
             WK-TOOL-CONTENTLEN WK-ESC WK-ESCMAX WK-ESCLEN
             WK-JERR
           PERFORM WK-ESC-APPEND-CHECK
           MOVE '"' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-TOOL-USED-PRESENT = 1
              MOVE ',"used":{' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
              IF WK-TOOL-RSS-PRESENT = 1
                 MOVE '"peak_rss_bytes":' TO WK-CHUNK
                 PERFORM WK-APPEND-LIT
                 MOVE WK-TOOL-PEAK-RSS TO WK-NUM-VAL
                 PERFORM WK-APPEND-NUM
                 MOVE ',' TO WK-CHUNK
                 PERFORM WK-APPEND-LIT
              END-IF
              MOVE '"system_us":' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
              MOVE WK-TOOL-SYSTEM-US TO WK-NUM-VAL
              PERFORM WK-APPEND-NUM
              MOVE ',"user_us":' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
              MOVE WK-TOOL-USER-US TO WK-NUM-VAL
              PERFORM WK-APPEND-NUM
              MOVE '}' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
           END-IF
           MOVE '}}' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM WK-APPEND-RECORD
           EXIT.

       WK-ERROR-TRIM-LEN.
           MOVE 0 TO WK-ERRORLEN
           PERFORM VARYING WK-I FROM 4096 BY -1 UNTIL WK-I < 1
              IF WK-ERROR(WK-I:1) NOT = SPACE
                 MOVE WK-I TO WK-ERRORLEN
                 EXIT PERFORM
              END-IF
           END-PERFORM
           EXIT.

       WK-PARSE-REPLY.
           MOVE "no_reply" TO WK-STATUS-NAME
           MOVE 8 TO WK-STATUS-NAMELEN
           MOVE 0 TO WK-HTTP-PRESENT WK-HTTP-VAL
           MOVE 0 TO WK-RESP-MODEL-PRESENT WK-RESP-MODELLEN
           MOVE 0 TO WK-RESP-PROVIDER-PRESENT
           MOVE 0 TO WK-RESP-PROVIDERLEN
           MOVE 0 TO WK-PROMPT-PRESENT WK-PROMPT-VAL
           MOVE 0 TO WK-COMPLETION-PRESENT WK-COMPLETION-VAL
           MOVE 0 TO WK-CACHED-PRESENT WK-CACHED-VAL
           MOVE 0 TO WK-REASONING-PRESENT WK-REASONING-VAL
           MOVE 0 TO WK-TEXTLEN
           MOVE "[]" TO WK-TOOLCALLS(1:2)
           MOVE 2 TO WK-TOOLCALLS-LEN
           MOVE 0 TO WK-TOOLCALLS-BAD
           MOVE SPACES TO WK-TOOLCALLS-ERR
           MOVE 0 TO WK-TC-COUNT WK-TC-POOL-USED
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
                       WHEN "not_sent"
                          MOVE "not_sent" TO WK-STATUS-NAME
                          MOVE 8 TO WK-STATUS-NAMELEN
                       WHEN "refused"
                          MOVE "refused" TO WK-STATUS-NAME
                          MOVE 7 TO WK-STATUS-NAMELEN
                       WHEN "incomplete"
                          MOVE "incomplete" TO WK-STATUS-NAME
                          MOVE 10 TO WK-STATUS-NAMELEN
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
      * Response provider.
           MOVE "response_provider" TO WK-KEY
           MOVE 17 TO WK-KEYLEN
           PERFORM WK-LOOKUP-KEY
           IF WK-CHILD > 0
              CALL "JSON-TYPE" USING WK-CHILD WK-TYPE
              IF WK-TYPE = 3
                 MOVE SPACES TO WK-JERR
                 MOVE 0 TO WK-RESP-PROVIDERLEN
                 CALL "JSON-GET-STRING" USING WK-CHILD
                   WK-RESP-PROVIDER WK-RESP-PROVIDERMAX
                   WK-RESP-PROVIDERLEN WK-JERR
                 IF FUNCTION TRIM(WK-JERR) NOT = SPACES
                    MOVE 0 TO WK-RESP-PROVIDERLEN
                 END-IF
                 IF WK-RESP-PROVIDERLEN > 0
                    MOVE 1 TO WK-RESP-PROVIDER-PRESENT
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
                    MOVE 1 TO WK-TOOLCALLS-BAD
                    MOVE "invalid tool_calls: expected array"
                      TO WK-TOOLCALLS-ERR
                 END-IF
              ELSE
                 IF WK-TYPE NOT = 7
                    MOVE 1 TO WK-TOOLCALLS-BAD
                    MOVE "invalid tool_calls: expected array"
                      TO WK-TOOLCALLS-ERR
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
           MOVE "cached_tokens" TO WK-KEY
           MOVE 13 TO WK-KEYLEN
           PERFORM WK-LOOKUP-KEY
           IF WK-CHILD > 0
              CALL "JSON-TYPE" USING WK-CHILD WK-TYPE
              IF WK-TYPE = 4
                 CALL "JSON-GET-INT" USING WK-CHILD WK-VAL WK-OK
                 IF WK-OK = 1 AND WK-VAL >= 0
                    MOVE 1 TO WK-CACHED-PRESENT
                    MOVE WK-VAL TO WK-CACHED-VAL
                 END-IF
              END-IF
           END-IF
           MOVE "reasoning_tokens" TO WK-KEY
           MOVE 16 TO WK-KEYLEN
           PERFORM WK-LOOKUP-KEY
           IF WK-CHILD > 0
              CALL "JSON-TYPE" USING WK-CHILD WK-TYPE
              IF WK-TYPE = 4
                 CALL "JSON-GET-INT" USING WK-CHILD WK-VAL WK-OK
                 IF WK-OK = 1 AND WK-VAL >= 0
                    MOVE 1 TO WK-REASONING-PRESENT
                    MOVE WK-VAL TO WK-REASONING-VAL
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
      * Validate and decode tool calls into the bounded table.
           IF WK-TOOLCALLS-BAD = 0
              PERFORM WK-EXTRACT-TOOLCALLS
              IF WK-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
           END-IF
           IF WK-TOOLCALLS-BAD = 1
              MOVE "failed" TO WK-STATUS-NAME
              MOVE 6 TO WK-STATUS-NAMELEN
              MOVE 1 TO WK-ERROR-PRESENT
              MOVE SPACES TO WK-ERROR
              MOVE WK-TOOLCALLS-ERR TO WK-ERROR
              PERFORM WK-ERROR-TRIM-LEN
              MOVE "[]" TO WK-TOOLCALLS(1:2)
              MOVE 2 TO WK-TOOLCALLS-LEN
              MOVE 0 TO WK-TC-COUNT
           END-IF
           IF WK-STATUS-NAMELEN = 9 AND
              WK-STATUS-NAME(1:9) = "completed" AND
              WK-WITH-TOOLS = 0 AND WK-TC-COUNT > 0 AND
              WK-ERROR-PRESENT = 0
              MOVE "failed" TO WK-STATUS-NAME
              MOVE 6 TO WK-STATUS-NAMELEN
              MOVE 1 TO WK-ERROR-PRESENT
              MOVE SPACES TO WK-ERROR
              MOVE 1 TO WK-STRPTR
              STRING "the model requested a tool that is not "
                "available" DELIMITED BY SIZE
                INTO WK-ERROR WITH POINTER WK-STRPTR
              END-STRING
              COMPUTE WK-ERRORLEN = WK-STRPTR - 1
           END-IF
           EXIT.

       WK-EXTRACT-TOOLCALLS.
           MOVE 0 TO WK-TC-COUNT WK-TC-POOL-USED
           MOVE SPACES TO WK-JERR
           CALL "JSON-PARSE" USING WK-TOOLCALLS WK-TOOLCALLS-LEN
             WK-JSON-ROOT WK-JERR WK-JERRPOS
           IF WK-JSON-ROOT = 0
              MOVE 1 TO WK-TOOLCALLS-BAD
              MOVE "invalid tool_calls: expected array"
                TO WK-TOOLCALLS-ERR
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING WK-JSON-ROOT WK-JSON-TYPE
           IF WK-JSON-TYPE NOT = 2
              MOVE 1 TO WK-TOOLCALLS-BAD
              MOVE "invalid tool_calls: expected array"
                TO WK-TOOLCALLS-ERR
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-ARRAY-COUNT" USING WK-JSON-ROOT WK-JSON-CNT
           IF WK-JSON-CNT > WK-TC-MAX
              MOVE 1 TO WK-FAIL
              MOVE "resource_limit: tool call count too large"
                TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING WK-TC-IDX FROM 1 BY 1
              UNTIL WK-TC-IDX > WK-JSON-CNT OR
                    WK-TOOLCALLS-BAD = 1 OR WK-FAIL = 1
              CALL "JSON-ARRAY-AT" USING WK-JSON-ROOT
                WK-TC-IDX WK-JSON-ITEM
              IF WK-JSON-ITEM = 0
                 MOVE 1 TO WK-TOOLCALLS-BAD
                 MOVE "invalid tool_calls entry: expected object"
                   TO WK-TOOLCALLS-ERR
              ELSE
                 PERFORM WK-EXTRACT-ONE-CALL
              END-IF
           END-PERFORM
           EXIT.

       WK-EXTRACT-ONE-CALL.
           MOVE WK-JSON-ITEM TO WK-JSON-NODE
           CALL "JSON-TYPE" USING WK-JSON-NODE WK-JSON-TYPE
           IF WK-JSON-TYPE NOT = 1
              MOVE 1 TO WK-TOOLCALLS-BAD
              MOVE "invalid tool_calls entry: expected object"
                TO WK-TOOLCALLS-ERR
              EXIT PARAGRAPH
           END-IF
      * id
           MOVE "id" TO WK-KEY
           MOVE 2 TO WK-KEYLEN
           CALL "JSON-FIND" USING WK-JSON-NODE WK-KEY WK-KEYLEN
             WK-CHILD
           IF WK-CHILD = 0
              MOVE 1 TO WK-TOOLCALLS-BAD
              MOVE "invalid tool_calls entry: missing non-empty id"
                TO WK-TOOLCALLS-ERR
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING WK-CHILD WK-JSON-TYPE
           IF WK-JSON-TYPE NOT = 3
              MOVE 1 TO WK-TOOLCALLS-BAD
              MOVE "invalid tool_calls entry: missing non-empty id"
                TO WK-TOOLCALLS-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO WK-JERR
           MOVE 0 TO WK-STRLEN
           CALL "JSON-GET-STRING" USING WK-CHILD WK-STR
             WK-STRMAX WK-STRLEN WK-JERR
           IF WK-JERR NOT = SPACES
              MOVE 1 TO WK-FAIL
              MOVE "resource_limit: tool call field too large"
                TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           PERFORM WK-CHECK-STR-BLANK
           IF WK-BLANK-FLAG = 1
              MOVE 1 TO WK-TOOLCALLS-BAD
              MOVE "invalid tool_calls entry: missing non-empty id"
                TO WK-TOOLCALLS-ERR
              EXIT PARAGRAPH
           END-IF
           PERFORM WK-CHECK-DUP-ID
           IF WK-DUP-FLAG = 1
              MOVE 1 TO WK-TOOLCALLS-BAD
              MOVE "invalid tool_calls: id is used twice"
                TO WK-TOOLCALLS-ERR
              EXIT PARAGRAPH
           END-IF
           PERFORM WK-TC-POOL-ADD
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE WK-POOL-OFF TO WK-TC-ID-OFF(WK-TC-IDX)
           MOVE WK-POOL-LEN TO WK-TC-ID-LEN(WK-TC-IDX)
      * type
           MOVE "type" TO WK-KEY
           MOVE 4 TO WK-KEYLEN
           CALL "JSON-FIND" USING WK-JSON-NODE WK-KEY WK-KEYLEN
             WK-CHILD
           IF WK-CHILD = 0
              MOVE 1 TO WK-TOOLCALLS-BAD
              MOVE "invalid tool_calls entry: missing type"
                TO WK-TOOLCALLS-ERR
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING WK-CHILD WK-JSON-TYPE
           IF WK-JSON-TYPE NOT = 3
              MOVE 1 TO WK-TOOLCALLS-BAD
              MOVE "invalid tool_calls entry: missing type"
                TO WK-TOOLCALLS-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO WK-JERR
           MOVE 0 TO WK-STRLEN
           CALL "JSON-GET-STRING" USING WK-CHILD WK-STR
             WK-STRMAX WK-STRLEN WK-JERR
           IF WK-JERR NOT = SPACES
              MOVE 1 TO WK-FAIL
              MOVE "resource_limit: tool call field too large"
                TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           IF WK-STRLEN NOT = 8
              MOVE 1 TO WK-TOOLCALLS-BAD
              MOVE "unsupported tool_call type: only function"
                TO WK-TOOLCALLS-ERR
              EXIT PARAGRAPH
           END-IF
           IF WK-STR(1:8) NOT = "function"
              MOVE 1 TO WK-TOOLCALLS-BAD
              MOVE "unsupported tool_call type: only function"
                TO WK-TOOLCALLS-ERR
              EXIT PARAGRAPH
           END-IF
           PERFORM WK-TC-POOL-ADD
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE WK-POOL-OFF TO WK-TC-TYPE-OFF(WK-TC-IDX)
           MOVE WK-POOL-LEN TO WK-TC-TYPE-LEN(WK-TC-IDX)
      * function object
           MOVE "function" TO WK-KEY
           MOVE 8 TO WK-KEYLEN
           CALL "JSON-FIND" USING WK-JSON-NODE WK-KEY WK-KEYLEN
             WK-CHILD
           IF WK-CHILD = 0
              MOVE 1 TO WK-TOOLCALLS-BAD
              MOVE "invalid tool_calls entry: missing function"
                TO WK-TOOLCALLS-ERR
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING WK-CHILD WK-JSON-TYPE
           IF WK-JSON-TYPE NOT = 1
              MOVE 1 TO WK-TOOLCALLS-BAD
              MOVE "invalid tool_calls entry: missing function"
                TO WK-TOOLCALLS-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE WK-CHILD TO WK-JSON-FUNC
      * function.name
           MOVE "name" TO WK-KEY
           MOVE 4 TO WK-KEYLEN
           CALL "JSON-FIND" USING WK-JSON-FUNC WK-KEY WK-KEYLEN
             WK-CHILD
           IF WK-CHILD = 0
              MOVE 1 TO WK-TOOLCALLS-BAD
              MOVE "invalid tool_calls entry: missing name"
                TO WK-TOOLCALLS-ERR
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING WK-CHILD WK-JSON-TYPE
           IF WK-JSON-TYPE NOT = 3
              MOVE 1 TO WK-TOOLCALLS-BAD
              MOVE "invalid tool_calls entry: missing name"
                TO WK-TOOLCALLS-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO WK-JERR
           MOVE 0 TO WK-STRLEN
           CALL "JSON-GET-STRING" USING WK-CHILD WK-STR
             WK-STRMAX WK-STRLEN WK-JERR
           IF WK-JERR NOT = SPACES
              MOVE 1 TO WK-FAIL
              MOVE "resource_limit: tool call field too large"
                TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           PERFORM WK-CHECK-STR-BLANK
           IF WK-BLANK-FLAG = 1
              MOVE 1 TO WK-TOOLCALLS-BAD
              MOVE "invalid tool_calls entry: missing name"
                TO WK-TOOLCALLS-ERR
              EXIT PARAGRAPH
           END-IF
           PERFORM WK-TC-POOL-ADD
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE WK-POOL-OFF TO WK-TC-NAME-OFF(WK-TC-IDX)
           MOVE WK-POOL-LEN TO WK-TC-NAME-LEN(WK-TC-IDX)
      * function.arguments
           MOVE "arguments" TO WK-KEY
           MOVE 9 TO WK-KEYLEN
           CALL "JSON-FIND" USING WK-JSON-FUNC WK-KEY WK-KEYLEN
             WK-CHILD
           IF WK-CHILD = 0
              MOVE 1 TO WK-TOOLCALLS-BAD
              MOVE "invalid tool_calls: missing arguments"
                TO WK-TOOLCALLS-ERR
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING WK-CHILD WK-JSON-TYPE
           IF WK-JSON-TYPE NOT = 3
              MOVE 1 TO WK-TOOLCALLS-BAD
              MOVE "invalid tool_calls: missing arguments"
                TO WK-TOOLCALLS-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO WK-JERR
           MOVE 0 TO WK-STRLEN
           CALL "JSON-GET-STRING" USING WK-CHILD WK-STR
             WK-STRMAX WK-STRLEN WK-JERR
           IF WK-JERR NOT = SPACES
              MOVE 1 TO WK-FAIL
              MOVE "resource_limit: tool call field too large"
                TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           PERFORM WK-TC-POOL-ADD
           IF WK-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE WK-POOL-OFF TO WK-TC-ARGS-OFF(WK-TC-IDX)
           MOVE WK-POOL-LEN TO WK-TC-ARGS-LEN(WK-TC-IDX)
           MOVE WK-TC-IDX TO WK-TC-COUNT
           EXIT.

       WK-CHECK-STR-BLANK.
           MOVE 1 TO WK-BLANK-FLAG
           IF WK-STRLEN = 0
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING WK-JI FROM 1 BY 1
              UNTIL WK-JI > WK-STRLEN OR WK-BLANK-FLAG = 0
              MOVE WK-STR(WK-JI:1) TO WK-JC
              EVALUATE WK-JC
                 WHEN SPACE
                    CONTINUE
                 WHEN X"09"
                    CONTINUE
                 WHEN X"0A"
                    CONTINUE
                 WHEN X"0D"
                    CONTINUE
                 WHEN X"0B"
                    CONTINUE
                 WHEN X"0C"
                    CONTINUE
                 WHEN OTHER
                    MOVE 0 TO WK-BLANK-FLAG
              END-EVALUATE
           END-PERFORM
           EXIT.

       WK-CHECK-DUP-ID.
           MOVE 0 TO WK-DUP-FLAG
           PERFORM VARYING WK-DUP-IDX FROM 1 BY 1
              UNTIL WK-DUP-IDX >= WK-TC-IDX OR WK-DUP-FLAG = 1
              IF WK-TC-ID-LEN(WK-DUP-IDX) = WK-STRLEN
                 MOVE WK-TC-ID-OFF(WK-DUP-IDX) TO WK-POOL-OFF
                 SUBTRACT 1 FROM WK-POOL-OFF
                 MOVE 1 TO WK-DUP-FLAG
                 PERFORM VARYING WK-JI FROM 1 BY 1
                    UNTIL WK-JI > WK-STRLEN OR WK-DUP-FLAG = 0
                    IF WK-TC-POOL(WK-POOL-OFF + WK-JI:1)
                       NOT = WK-STR(WK-JI:1)
                       MOVE 0 TO WK-DUP-FLAG
                    END-IF
                 END-PERFORM
              END-IF
           END-PERFORM
           EXIT.

       WK-TC-POOL-ADD.
           MOVE 0 TO WK-POOL-OFF WK-POOL-LEN
           IF WK-STRLEN = 0
              MOVE 1 TO WK-POOL-OFF
              EXIT PARAGRAPH
           END-IF
           IF WK-TC-POOL-USED + WK-STRLEN > WK-TC-POOLMAX
              MOVE 1 TO WK-FAIL
              MOVE "resource_limit: tool call data too large"
                TO WK-ERRMSG
              EXIT PARAGRAPH
           END-IF
           COMPUTE WK-POOL-OFF = WK-TC-POOL-USED + 1
           MOVE WK-STRLEN TO WK-POOL-LEN
           MOVE WK-STR(1:WK-STRLEN)
             TO WK-TC-POOL(WK-POOL-OFF:WK-STRLEN)
           ADD WK-STRLEN TO WK-TC-POOL-USED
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
           MOVE "JOURNAL" TO WK-APPEND-CTX
           MOVE 0 TO WK-PAYLOADLEN
           MOVE '{"kind":"receipt","id":"' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-MODEL-IDLEN > 0
              MOVE WK-MODEL-ID(1:WK-MODEL-IDLEN)
                TO WK-PAYLOAD(WK-PAYLOADLEN + 1:WK-MODEL-IDLEN)
              ADD WK-MODEL-IDLEN TO WK-PAYLOADLEN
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
           MOVE ',"response_provider":' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-RESP-PROVIDER-PRESENT = 1
              MOVE '"' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
              CALL "JSON-ESCAPE" USING WK-RESP-PROVIDER
                WK-RESP-PROVIDERLEN WK-ESC WK-ESCMAX WK-ESCLEN
                WK-JERR
              PERFORM WK-ESC-APPEND-CHECK
              MOVE '"' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
           ELSE
              MOVE 'null' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
           END-IF
           MOVE ',"response_model":' TO WK-CHUNK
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
           MOVE ',"cached_tokens":' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-CACHED-PRESENT = 1
              MOVE WK-CACHED-VAL TO WK-NUM-VAL
              PERFORM WK-APPEND-NUM
           ELSE
              MOVE 'null' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
           END-IF
           MOVE ',"completion_tokens":' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-COMPLETION-PRESENT = 1
              MOVE WK-COMPLETION-VAL TO WK-NUM-VAL
              PERFORM WK-APPEND-NUM
           ELSE
              MOVE 'null' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
           END-IF
           MOVE ',"reasoning_tokens":' TO WK-CHUNK
           PERFORM WK-APPEND-LIT
           IF WK-REASONING-PRESENT = 1
              MOVE WK-REASONING-VAL TO WK-NUM-VAL
              PERFORM WK-APPEND-NUM
           ELSE
              MOVE 'null' TO WK-CHUNK
              PERFORM WK-APPEND-LIT
           END-IF
           MOVE ',"billing":' TO WK-CHUNK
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
           MOVE "JOURNAL" TO WK-APPEND-CTX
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
              IF WK-APPEND-CTX = "PROFILE"
                 MOVE "resource_limit: provider profile too large"
                   TO WK-ERRMSG
              ELSE
                 MOVE "journal record too large" TO WK-ERRMSG
              END-IF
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
              IF WK-APPEND-CTX = "PROFILE"
                 MOVE "resource_limit: provider profile too large"
                   TO WK-ERRMSG
              ELSE
                 MOVE "journal record too large" TO WK-ERRMSG
              END-IF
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
              IF WK-APPEND-CTX = "PROFILE"
                 MOVE "resource_limit: provider profile too large"
                   TO WK-ERRMSG
              ELSE
                 MOVE "journal record too large" TO WK-ERRMSG
              END-IF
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
