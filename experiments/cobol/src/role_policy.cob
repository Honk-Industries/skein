       IDENTIFICATION DIVISION.
       PROGRAM-ID. ROLE-POLICY.
      * Worker-side role and delegation policy.
      *
      * Entry ROLE-POLICY-RESOLVE implements the effective permissions a
      * COBOL subagent worker derives from a subagent job and the lead and
      * specialist roles resolved by ROLE-OPEN (src/role.cob).
      *
      * LINKAGE layout (all scalar arguments passed BY REFERENCE):
      *   L-CONFIG               PIC X(4096)
      *   L-CONFIGLEN            PIC S9(9) COMP-5
      *   L-HERE                 PIC X(4096)
      *   L-HERELEN              PIC S9(9) COMP-5
      *   L-ROLE                 PIC X(256)
      *   L-ROLELEN              PIC S9(9) COMP-5
      *   L-LEAD-ROLE            PIC X(256)
      *   L-LEAD-ROLELEN         PIC S9(9) COMP-5
      *   L-ROUTE-NAME           PIC X(256)
      *   L-ROUTE-NAMELEN        PIC S9(9) COMP-5
      *   L-BILLING              PIC X(32)
      *   L-BILLINGLEN           PIC S9(9) COMP-5
      *   L-BY-USER              PIC S9(4) COMP-5
      *   L-ROUTE-EXPLICIT       PIC S9(4) COMP-5
      *   L-CHANGES              PIC S9(4) COMP-5
      *   L-JOB-REQUESTS         PIC S9(9) COMP-5
      *   L-JOB-TOOLCALLS-PRESENT PIC S9(4) COMP-5
      *   L-JOB-TOOLCALLS        PIC S9(9) COMP-5
      *   L-JOB-SECONDS          PIC S9(9) COMP-5
      *   L-SYSTEM               PIC X(1048576)
      *   L-SYSTEMLEN            PIC S9(9) COMP-5
      *   L-SYSTEM-PRESENT       PIC S9(4) COMP-5
      *   L-VIEW-OUT             PIC X(1048576)
      *   L-VIEW-MAX             PIC S9(9) COMP-5
      *   L-VIEW-LEN             PIC S9(9) COMP-5
      *   L-SYSTEM-OUT           PIC X(1048576)
      *   L-SYSTEM-MAX           PIC S9(9) COMP-5
      *   L-SYSTEM-LEN           PIC S9(9) COMP-5
      *   L-SYSTEM-OUT-PRESENT   PIC S9(4) COMP-5
      *   L-REQUESTS-OUT         PIC S9(9) COMP-5
      *   L-TOOLCALLS-OUT        PIC S9(9) COMP-5
      *   L-WALL-OUT             PIC S9(9) COMP-5
      *   L-ERR                  PIC X(512)
      *
      * On failure L-ERR is nonblank and all output lengths, presence flags
      * and limit values are cleared. L-VIEW-OUT holds "null" or a canonical
      * JSON object with read, write, timeout_seconds and max_output_bytes.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 RP-SYS-CAP PIC S9(9) COMP-5 VALUE 131200.
       01 RP-OUT-CAP PIC S9(9) COMP-5 VALUE 1048576.
       01 RP-REALMAX PIC S9(9) COMP-5 VALUE 4096.
       01 RP-JSON PIC X(1048576).
       01 RP-JSONLEN PIC S9(9) COMP-5.
       01 RP-JSONMAX PIC S9(9) COMP-5 VALUE 1048576.
       01 RP-OPEN-ERR PIC X(512).
       01 RP-ERR PIC X(512).
       01 RP-ERRBUF PIC X(512).
       01 RP-ERRLEN PIC S9(9) COMP-5.
       01 RP-LIT PIC X(512).
       01 RP-LITLEN PIC S9(9) COMP-5.
       01 RP-VAR-STR PIC X(4096).
       01 RP-VAR-LEN PIC S9(9) COMP-5.
       01 RP-STR PIC X(1048576).
       01 RP-STRLEN PIC S9(9) COMP-5.
       01 RP-ESC PIC X(1048576).
       01 RP-ESCLEN PIC S9(9) COMP-5.
       01 RP-FAIL PIC S9(4) COMP-5.
       01 RP-ROLE-NAME PIC X(256).
       01 RP-ROLE-NAMELEN PIC S9(9) COMP-5.
       01 RP-LEAD-NAME PIC X(256).
       01 RP-LEAD-NAMELEN PIC S9(9) COMP-5.
       01 RP-ROUTE-NAME PIC X(256).
       01 RP-ROUTE-NAMELEN PIC S9(9) COMP-5.
       01 RP-BILLING PIC X(32).
       01 RP-BILLING-LEN PIC S9(9) COMP-5.
       01 RP-SAME-ROLE PIC S9(4) COMP-5.
       01 RP-SLOT PIC S9(9) COMP-5.
       01 RP-V-SLOT PIC S9(9) COMP-5.
       01 RP-ROOT PIC S9(9) COMP-5.
       01 RP-PARENT PIC S9(9) COMP-5.
       01 RP-CHILD PIC S9(9) COMP-5.
       01 RP-ITEM PIC S9(9) COMP-5.
       01 RP-KEY PIC X(256).
       01 RP-KEYLEN PIC S9(9) COMP-5.
       01 RP-JERR PIC X(32).
       01 RP-JERRPOS PIC S9(9) COMP-5.
       01 RP-TYPE PIC S9(9) COMP-5.
       01 RP-VAL PIC S9(18) COMP-5.
       01 RP-OK PIC S9(9) COMP-5.
       01 RP-CNT PIC S9(9) COMP-5.
       01 RP-I PIC S9(9) COMP-5.
       01 RP-LITI PIC S9(9) COMP-5.
       01 RP-FMTI PIC S9(9) COMP-5.
       01 RP-OSI PIC S9(9) COMP-5.
       01 RP-J PIC S9(9) COMP-5.
       01 RP-K PIC S9(9) COMP-5.
       01 RP-N PIC S9(9) COMP-5.
       01 RP-IDX PIC S9(9) COMP-5.
       01 RP-IDX2 PIC S9(9) COMP-5.
       01 RP-BASE PIC S9(9) COMP-5.
       01 RP-SRC-BASE PIC S9(9) COMP-5.
       01 RP-DST-BASE PIC S9(9) COMP-5.
       01 RP-TMP-STR PIC X(131200).
       01 RP-TMP-LEN PIC S9(9) COMP-5.
       01 RP-TMP-PATH PIC X(4096).
       01 RP-TMP-PATHLEN PIC S9(9) COMP-5.
       01 RP-REAL PIC X(4096).
       01 RP-REALLEN PIC S9(9) COMP-5.
       01 RP-ISDIR PIC S9(9) COMP-5.
       01 RP-RC PIC S9(9) COMP-5.
       01 RP-HERE-DONE PIC S9(4) COMP-5.
       01 RP-HERE-REAL PIC X(4096).
       01 RP-HERE-REALLEN PIC S9(9) COMP-5.
       01 RP-M-SLOT PIC S9(9) COMP-5.
       01 RP-M-NEEDLE PIC X(256).
       01 RP-M-NEEDLELEN PIC S9(9) COMP-5.
       01 RP-M-FOUND PIC S9(4) COMP-5.
       01 RP-OPTIN PIC S9(4) COMP-5.
       01 RP-PROJ-ROOT PIC X(4096).
       01 RP-PROJ-ROOT-LEN PIC S9(9) COMP-5.
       01 RP-PROJ-ROOT-POS PIC S9(9) COMP-5.
       01 RP-PROJ-ROOT-FOUND PIC S9(4) COMP-5.
       01 RP-PROJ-ROOT-REAL PIC X(4096).
       01 RP-PROJ-ROOT-REALLEN PIC S9(9) COMP-5.
       01 RP-ENTRY PIC X(256).
       01 RP-ENTRYLEN PIC S9(9) COMP-5.
       01 RP-COLON PIC S9(9) COMP-5.
       01 RP-DIRLEN PIC S9(9) COMP-5.
       01 RP-NAMELEN PIC S9(9) COMP-5.
       01 RP-DIRBUF PIC X(4096).
       01 RP-ROUTE-ALLOWED PIC S9(4) COMP-5.
       01 RP-V-RAW PIC X(4096).
       01 RP-V-RAWLEN PIC S9(9) COMP-5.
       01 RP-CA PIC X(4096).
       01 RP-CALEN PIC S9(9) COMP-5.
       01 RP-CB PIC X(4096).
       01 RP-CBLEN PIC S9(9) COMP-5.
       01 RP-COVERED PIC S9(4) COMP-5.
       01 RP-FOUND-COVER PIC S9(4) COMP-5.
       01 RP-COV-SLOT PIC S9(9) COMP-5.
       01 RP-OS-ERRNO PIC S9(9) COMP-5.
       01 RP-OS-TEXT PIC X(128).
       01 RP-OS-TEXTLEN PIC S9(9) COMP-5.
       01 RP-FMT-VAL PIC S9(18) COMP-5.
       01 RP-FMT-D PIC Z(17)9.
       01 RP-FMT-X PIC X(18).
       01 RP-FMT-OUT PIC X(18).
       01 RP-FMT-LEN PIC S9(9) COMP-5.
       01 RP-VOUT PIC X(1048576).
       01 RP-VOUTLEN PIC S9(9) COMP-5.
       01 RP-EFF-VIEW-PRESENT PIC S9(4) COMP-5.
       01 RP-EFF-READ-COUNT PIC S9(9) COMP-5.
       01 RP-EFF-READ-TEXT PIC X(4096) OCCURS 64.
       01 RP-EFF-READ-LEN PIC S9(9) COMP-5 OCCURS 64.
       01 RP-EFF-WRITE-COUNT PIC S9(9) COMP-5.
       01 RP-EFF-WRITE-TEXT PIC X(4096) OCCURS 64.
       01 RP-EFF-WRITE-LEN PIC S9(9) COMP-5 OCCURS 64.
       01 RP-EFF-TIMEOUT PIC S9(18) COMP-5.
       01 RP-EFF-MAXOUT PIC S9(18) COMP-5.
       01 RP-LIM-REQ-EFF PIC S9(18) COMP-5.
       01 RP-LIM-TOOL-EFF PIC S9(18) COMP-5.
       01 RP-LIM-WALL-EFF PIC S9(18) COMP-5.
       01 RP-DUPE PIC S9(4) COMP-5.

      * Current role JSON extraction fields.
       01 P-FROM PIC X(16).
       01 P-FROM-LEN PIC S9(9) COMP-5.
       01 P-FILE-COUNT PIC S9(9) COMP-5.
       01 P-FILE-TEXT PIC X(4096) OCCURS 8.
       01 P-FILE-LEN PIC S9(9) COMP-5 OCCURS 8.
       01 P-ROUTE-COUNT PIC S9(9) COMP-5.
       01 P-ROUTE-TEXT PIC X(256) OCCURS 64.
       01 P-ROUTE-LEN PIC S9(9) COMP-5 OCCURS 64.
       01 P-PREF-PRESENT PIC S9(4) COMP-5.
       01 P-PREF-TEXT PIC X(256).
       01 P-PREF-LEN PIC S9(9) COMP-5.
       01 P-DEL-COUNT PIC S9(9) COMP-5.
       01 P-DEL-TEXT PIC X(256) OCCURS 64.
       01 P-DEL-LEN PIC S9(9) COMP-5 OCCURS 64.
       01 P-AUTO PIC S9(4) COMP-5.
       01 P-ALLOW-COUNT PIC S9(9) COMP-5.
       01 P-ALLOW-TEXT PIC X(256) OCCURS 64.
       01 P-ALLOW-LEN PIC S9(9) COMP-5 OCCURS 64.
       01 P-SUB-PRESENT PIC S9(4) COMP-5.
       01 P-SUB-COUNT PIC S9(9) COMP-5.
       01 P-SUB-TEXT PIC X(256) OCCURS 64.
       01 P-SUB-LEN PIC S9(9) COMP-5 OCCURS 64.
       01 P-SYS-PRESENT PIC S9(4) COMP-5.
       01 P-SYS-LEN PIC S9(9) COMP-5.
       01 P-SYS-TEXT PIC X(131200).
       01 P-VIEW-PRESENT PIC S9(4) COMP-5.
       01 P-VREAD-COUNT PIC S9(9) COMP-5.
       01 P-VREAD-TEXT PIC X(4096) OCCURS 32.
       01 P-VREAD-LEN PIC S9(9) COMP-5 OCCURS 32.
       01 P-VWRITE-COUNT PIC S9(9) COMP-5.
       01 P-VWRITE-TEXT PIC X(4096) OCCURS 32.
       01 P-VWRITE-LEN PIC S9(9) COMP-5 OCCURS 32.
       01 P-VTIMEOUT PIC S9(18) COMP-5.
       01 P-VMAXOUT PIC S9(18) COMP-5.
       01 P-LIM-REQ PIC S9(18) COMP-5.
       01 P-LIM-TOOL PIC S9(18) COMP-5.
       01 P-LIM-WALL PIC S9(18) COMP-5.

      * Snapshot slots: 1 = specialist role, 2 = lead role.
       01 SN-FROM PIC X(16) OCCURS 2.
       01 SN-FROM-LEN PIC S9(9) COMP-5 OCCURS 2.
       01 SN-FILE-COUNT PIC S9(9) COMP-5 OCCURS 2.
       01 SN-FILE-TEXT PIC X(4096) OCCURS 16.
       01 SN-FILE-LEN PIC S9(9) COMP-5 OCCURS 16.
       01 SN-ROUTE-COUNT PIC S9(9) COMP-5 OCCURS 2.
       01 SN-ROUTE-TEXT PIC X(256) OCCURS 128.
       01 SN-ROUTE-LEN PIC S9(9) COMP-5 OCCURS 128.
       01 SN-PREF-PRESENT PIC S9(4) COMP-5 OCCURS 2.
       01 SN-PREF-TEXT PIC X(256) OCCURS 2.
       01 SN-PREF-LEN PIC S9(9) COMP-5 OCCURS 2.
       01 SN-DEL-COUNT PIC S9(9) COMP-5 OCCURS 2.
       01 SN-DEL-TEXT PIC X(256) OCCURS 128.
       01 SN-DEL-LEN PIC S9(9) COMP-5 OCCURS 128.
       01 SN-AUTO PIC S9(4) COMP-5 OCCURS 2.
       01 SN-ALLOW-COUNT PIC S9(9) COMP-5 OCCURS 2.
       01 SN-ALLOW-TEXT PIC X(256) OCCURS 128.
       01 SN-ALLOW-LEN PIC S9(9) COMP-5 OCCURS 128.
       01 SN-SUB-PRESENT PIC S9(4) COMP-5 OCCURS 2.
       01 SN-SUB-COUNT PIC S9(9) COMP-5 OCCURS 2.
       01 SN-SUB-TEXT PIC X(256) OCCURS 128.
       01 SN-SUB-LEN PIC S9(9) COMP-5 OCCURS 128.
       01 SN-SYS-PRESENT PIC S9(4) COMP-5 OCCURS 2.
       01 SN-SYS-LEN PIC S9(9) COMP-5 OCCURS 2.
       01 SN-SYS-TEXT PIC X(131200) OCCURS 2.
       01 SN-VIEW-PRESENT PIC S9(4) COMP-5 OCCURS 2.
       01 SN-VREAD-COUNT PIC S9(9) COMP-5 OCCURS 2.
       01 SN-VREAD-TEXT PIC X(4096) OCCURS 64.
       01 SN-VREAD-LEN PIC S9(9) COMP-5 OCCURS 64.
       01 SN-VWRITE-COUNT PIC S9(9) COMP-5 OCCURS 2.
       01 SN-VWRITE-TEXT PIC X(4096) OCCURS 64.
       01 SN-VWRITE-LEN PIC S9(9) COMP-5 OCCURS 64.
       01 SN-VTIMEOUT PIC S9(18) COMP-5 OCCURS 2.
       01 SN-VMAXOUT PIC S9(18) COMP-5 OCCURS 2.
       01 SN-LIM-REQ PIC S9(18) COMP-5 OCCURS 2.
       01 SN-LIM-TOOL PIC S9(18) COMP-5 OCCURS 2.
       01 SN-LIM-WALL PIC S9(18) COMP-5 OCCURS 2.

      * Canonical resolved views per slot.
       01 CV-PRESENT PIC S9(4) COMP-5 OCCURS 2.
       01 CV-READ-COUNT PIC S9(9) COMP-5 OCCURS 2.
       01 CV-READ-TEXT PIC X(4096) OCCURS 64.
       01 CV-READ-LEN PIC S9(9) COMP-5 OCCURS 64.
       01 CV-WRITE-COUNT PIC S9(9) COMP-5 OCCURS 2.
       01 CV-WRITE-TEXT PIC X(4096) OCCURS 64.
       01 CV-WRITE-LEN PIC S9(9) COMP-5 OCCURS 64.
       01 CV-TIMEOUT PIC S9(18) COMP-5 OCCURS 2.
       01 CV-MAXOUT PIC S9(18) COMP-5 OCCURS 2.

       LINKAGE SECTION.
       01 L-CONFIG PIC X(4096).
       01 L-CONFIGLEN PIC S9(9) COMP-5.
       01 L-HERE PIC X(4096).
       01 L-HERELEN PIC S9(9) COMP-5.
       01 L-ROLE PIC X(256).
       01 L-ROLELEN PIC S9(9) COMP-5.
       01 L-LEAD-ROLE PIC X(256).
       01 L-LEAD-ROLELEN PIC S9(9) COMP-5.
       01 L-ROUTE-NAME PIC X(256).
       01 L-ROUTE-NAMELEN PIC S9(9) COMP-5.
       01 L-BILLING PIC X(32).
       01 L-BILLINGLEN PIC S9(9) COMP-5.
       01 L-BY-USER PIC S9(4) COMP-5.
       01 L-ROUTE-EXPLICIT PIC S9(4) COMP-5.
       01 L-CHANGES PIC S9(4) COMP-5.
       01 L-JOB-REQUESTS PIC S9(9) COMP-5.
       01 L-JOB-TOOLCALLS-PRESENT PIC S9(4) COMP-5.
       01 L-JOB-TOOLCALLS PIC S9(9) COMP-5.
       01 L-JOB-SECONDS PIC S9(9) COMP-5.
       01 L-SYSTEM PIC X(1048576).
       01 L-SYSTEMLEN PIC S9(9) COMP-5.
       01 L-SYSTEM-PRESENT PIC S9(4) COMP-5.
       01 L-VIEW-OUT PIC X(1048576).
       01 L-VIEW-MAX PIC S9(9) COMP-5.
       01 L-VIEW-LEN PIC S9(9) COMP-5.
       01 L-SYSTEM-OUT PIC X(1048576).
       01 L-SYSTEM-MAX PIC S9(9) COMP-5.
       01 L-SYSTEM-LEN PIC S9(9) COMP-5.
       01 L-SYSTEM-OUT-PRESENT PIC S9(4) COMP-5.
       01 L-REQUESTS-OUT PIC S9(9) COMP-5.
       01 L-TOOLCALLS-OUT PIC S9(9) COMP-5.
       01 L-WALL-OUT PIC S9(9) COMP-5.
       01 L-ERR PIC X(512).
       PROCEDURE DIVISION.
       ENTRY "ROLE-POLICY-RESOLVE" USING
             L-CONFIG L-CONFIGLEN
             L-HERE L-HERELEN
             L-ROLE L-ROLELEN
             L-LEAD-ROLE L-LEAD-ROLELEN
             L-ROUTE-NAME L-ROUTE-NAMELEN
             L-BILLING L-BILLINGLEN
             L-BY-USER
             L-ROUTE-EXPLICIT
             L-CHANGES
             L-JOB-REQUESTS
             L-JOB-TOOLCALLS-PRESENT L-JOB-TOOLCALLS
             L-JOB-SECONDS
             L-SYSTEM L-SYSTEMLEN L-SYSTEM-PRESENT
             L-VIEW-OUT L-VIEW-MAX L-VIEW-LEN
             L-SYSTEM-OUT L-SYSTEM-MAX L-SYSTEM-LEN
             L-SYSTEM-OUT-PRESENT
             L-REQUESTS-OUT L-TOOLCALLS-OUT L-WALL-OUT
             L-ERR.
           MOVE 0 TO RP-FAIL RP-HERE-DONE RP-EFF-VIEW-PRESENT
           MOVE 0 TO L-VIEW-LEN L-SYSTEM-LEN L-SYSTEM-OUT-PRESENT
           MOVE 0 TO L-REQUESTS-OUT L-TOOLCALLS-OUT L-WALL-OUT
           MOVE SPACES TO RP-ERR RP-ERRBUF RP-OPEN-ERR L-ERR
           MOVE SPACES TO RP-ROLE-NAME RP-LEAD-NAME
           MOVE SPACES TO RP-ROUTE-NAME RP-BILLING
           MOVE 0 TO RP-ROLE-NAMELEN RP-LEAD-NAMELEN
           MOVE 0 TO RP-ROUTE-NAMELEN RP-BILLING-LEN
           MOVE 0 TO RP-SAME-ROLE
           IF L-ROLELEN > 0
              MOVE L-ROLE(1:L-ROLELEN)
                TO RP-ROLE-NAME(1:L-ROLELEN)
              MOVE L-ROLELEN TO RP-ROLE-NAMELEN
           END-IF
           IF L-ROUTE-NAMELEN > 0
              MOVE L-ROUTE-NAME(1:L-ROUTE-NAMELEN)
                TO RP-ROUTE-NAME(1:L-ROUTE-NAMELEN)
              MOVE L-ROUTE-NAMELEN TO RP-ROUTE-NAMELEN
           END-IF
           IF L-BILLINGLEN > 0
              MOVE L-BILLING(1:L-BILLINGLEN)
                TO RP-BILLING(1:L-BILLINGLEN)
              MOVE L-BILLINGLEN TO RP-BILLING-LEN
           END-IF
           IF L-LEAD-ROLELEN = 0
              MOVE RP-ROLE-NAME TO RP-LEAD-NAME
              MOVE RP-ROLE-NAMELEN TO RP-LEAD-NAMELEN
              MOVE 1 TO RP-SAME-ROLE
           ELSE
              MOVE L-LEAD-ROLE(1:L-LEAD-ROLELEN)
                TO RP-LEAD-NAME(1:L-LEAD-ROLELEN)
              MOVE L-LEAD-ROLELEN TO RP-LEAD-NAMELEN
              IF L-LEAD-ROLELEN = RP-ROLE-NAMELEN
                 IF L-LEAD-ROLE(1:L-LEAD-ROLELEN) =
                    RP-ROLE-NAME(1:RP-ROLE-NAMELEN)
                    MOVE 1 TO RP-SAME-ROLE
                 END-IF
              END-IF
           END-IF
           PERFORM RP-OPEN-ROLES
           IF RP-FAIL = 0
              PERFORM RP-CHECK-DELEGATION
           END-IF
           IF RP-FAIL = 0
              PERFORM RP-EFFECTIVE-VIEW
           END-IF
           IF RP-FAIL = 0
              PERFORM RP-EMIT-VIEW
           END-IF
           IF RP-FAIL = 0
              PERFORM RP-EFFECTIVE-SYSTEM
           END-IF
           IF RP-FAIL = 0
              PERFORM RP-EFFECTIVE-LIMITS
           END-IF
           IF RP-FAIL NOT = 0
              MOVE 0 TO L-VIEW-LEN L-SYSTEM-LEN
              MOVE 0 TO L-SYSTEM-OUT-PRESENT
              MOVE 0 TO L-REQUESTS-OUT L-TOOLCALLS-OUT
              MOVE 0 TO L-WALL-OUT
              MOVE SPACES TO L-ERR
              MOVE RP-ERR TO L-ERR
           END-IF
           GOBACK.

       RP-OPEN-ROLES.
           IF RP-SAME-ROLE = 1
              CALL "ROLE-OPEN" USING L-CONFIG L-CONFIGLEN
                RP-ROLE-NAME RP-ROLE-NAMELEN
                L-HERE L-HERELEN RP-JSON RP-JSONMAX
                RP-JSONLEN RP-OPEN-ERR
              IF RP-OPEN-ERR NOT = SPACES
                 MOVE RP-OPEN-ERR TO RP-ERR
                 MOVE 1 TO RP-FAIL
              ELSE
                 MOVE 1 TO RP-SLOT
                 PERFORM RP-PARSE-AND-SAVE
                 IF RP-FAIL = 0
                    PERFORM RP-COPY-SLOT-1-TO-2
                 END-IF
              END-IF
           ELSE
              CALL "ROLE-OPEN" USING L-CONFIG L-CONFIGLEN
                RP-LEAD-NAME RP-LEAD-NAMELEN
                L-HERE L-HERELEN RP-JSON RP-JSONMAX
                RP-JSONLEN RP-OPEN-ERR
              IF RP-OPEN-ERR NOT = SPACES
                 MOVE RP-OPEN-ERR TO RP-ERR
                 MOVE 1 TO RP-FAIL
              ELSE
                 MOVE 2 TO RP-SLOT
                 PERFORM RP-PARSE-AND-SAVE
              END-IF
              IF RP-FAIL = 0
                 CALL "ROLE-OPEN" USING L-CONFIG L-CONFIGLEN
                   RP-ROLE-NAME RP-ROLE-NAMELEN
                   L-HERE L-HERELEN RP-JSON RP-JSONMAX
                   RP-JSONLEN RP-OPEN-ERR
                 IF RP-OPEN-ERR NOT = SPACES
                    MOVE RP-OPEN-ERR TO RP-ERR
                    MOVE 1 TO RP-FAIL
                 ELSE
                    MOVE 1 TO RP-SLOT
                    PERFORM RP-PARSE-AND-SAVE
                 END-IF
              END-IF
           END-IF.

       RP-PARSE-AND-SAVE.
           PERFORM RP-EXTRACT
           IF RP-FAIL = 0
              PERFORM RP-SAVE-SLOT
           END-IF.

       RP-EXTRACT.
           MOVE SPACES TO P-FROM P-PREF-TEXT P-SYS-TEXT
           MOVE 0 TO P-FROM-LEN P-FILE-COUNT P-ROUTE-COUNT
           MOVE 0 TO P-PREF-PRESENT P-PREF-LEN P-DEL-COUNT P-AUTO
           MOVE 0 TO P-ALLOW-COUNT P-SUB-PRESENT P-SUB-COUNT
           MOVE 0 TO P-SYS-PRESENT P-SYS-LEN P-VIEW-PRESENT
           MOVE 0 TO P-VREAD-COUNT P-VWRITE-COUNT
           MOVE 60 TO P-VTIMEOUT
           MOVE 16384 TO P-VMAXOUT
           MOVE 20 TO P-LIM-REQ
           MOVE 40 TO P-LIM-TOOL
           MOVE 600 TO P-LIM-WALL
           CALL "JSON-PARSE" USING RP-JSON RP-JSONLEN RP-ROOT
             RP-JERR RP-JERRPOS
           IF RP-ROOT = 0
              MOVE 1 TO RP-FAIL
              MOVE SPACES TO RP-ERR
              MOVE "invalid canonical role JSON" TO RP-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE "from" TO RP-KEY
           MOVE 4 TO RP-KEYLEN
           CALL "JSON-FIND" USING RP-ROOT RP-KEY RP-KEYLEN RP-CHILD
           IF RP-CHILD > 0
              CALL "JSON-GET-STRING" USING RP-CHILD RP-TMP-STR
                RP-SYS-CAP RP-TMP-LEN RP-JERR
              IF RP-JERR = SPACES AND RP-TMP-LEN <= 16
                 MOVE RP-TMP-LEN TO P-FROM-LEN
                 IF RP-TMP-LEN > 0
                    MOVE RP-TMP-STR(1:RP-TMP-LEN)
                      TO P-FROM(1:RP-TMP-LEN)
                 END-IF
              END-IF
           END-IF
           PERFORM RP-EXTRACT-FILES
           PERFORM RP-EXTRACT-ROUTES
           PERFORM RP-EXTRACT-PREF
           PERFORM RP-EXTRACT-DEL
           PERFORM RP-EXTRACT-AUTO
           PERFORM RP-EXTRACT-ALLOW
           PERFORM RP-EXTRACT-SUB
           PERFORM RP-EXTRACT-SYS
           PERFORM RP-EXTRACT-VIEW
           PERFORM RP-EXTRACT-LIMITS.

       RP-EXTRACT-FILES.
           MOVE "files" TO RP-KEY
           MOVE 5 TO RP-KEYLEN
           CALL "JSON-FIND" USING RP-ROOT RP-KEY RP-KEYLEN RP-CHILD
           IF RP-CHILD <= 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING RP-CHILD RP-TYPE
           IF RP-TYPE NOT = 2
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-ARRAY-COUNT" USING RP-CHILD RP-CNT
           IF RP-CNT > 8
              MOVE 8 TO RP-CNT
           END-IF
           PERFORM VARYING RP-I FROM 1 BY 1 UNTIL RP-I > RP-CNT
              CALL "JSON-ARRAY-AT" USING RP-CHILD RP-I RP-ITEM
              CALL "JSON-GET-STRING" USING RP-ITEM RP-TMP-STR
                RP-SYS-CAP RP-TMP-LEN RP-JERR
              IF RP-JERR = SPACES AND RP-TMP-LEN <= 4096
                 ADD 1 TO P-FILE-COUNT
                 MOVE RP-TMP-LEN TO P-FILE-LEN(P-FILE-COUNT)
                 IF RP-TMP-LEN > 0
                    MOVE RP-TMP-STR(1:RP-TMP-LEN)
                      TO P-FILE-TEXT(P-FILE-COUNT)(1:RP-TMP-LEN)
                 END-IF
              END-IF
           END-PERFORM.

       RP-EXTRACT-ROUTES.
           MOVE "routes" TO RP-KEY
           MOVE 6 TO RP-KEYLEN
           CALL "JSON-FIND" USING RP-ROOT RP-KEY RP-KEYLEN RP-CHILD
           IF RP-CHILD <= 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING RP-CHILD RP-TYPE
           IF RP-TYPE NOT = 2
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-ARRAY-COUNT" USING RP-CHILD RP-CNT
           IF RP-CNT > 64
              MOVE 64 TO RP-CNT
           END-IF
           PERFORM VARYING RP-I FROM 1 BY 1 UNTIL RP-I > RP-CNT
              CALL "JSON-ARRAY-AT" USING RP-CHILD RP-I RP-ITEM
              CALL "JSON-GET-STRING" USING RP-ITEM RP-TMP-STR
                RP-SYS-CAP RP-TMP-LEN RP-JERR
              IF RP-JERR = SPACES AND RP-TMP-LEN <= 256
                 ADD 1 TO P-ROUTE-COUNT
                 MOVE RP-TMP-LEN TO P-ROUTE-LEN(P-ROUTE-COUNT)
                 IF RP-TMP-LEN > 0
                    MOVE RP-TMP-STR(1:RP-TMP-LEN)
                      TO P-ROUTE-TEXT(P-ROUTE-COUNT)(1:RP-TMP-LEN)
                 END-IF
              END-IF
           END-PERFORM.

       RP-EXTRACT-PREF.
           MOVE "preferred_model" TO RP-KEY
           MOVE 15 TO RP-KEYLEN
           CALL "JSON-FIND" USING RP-ROOT RP-KEY RP-KEYLEN RP-CHILD
           IF RP-CHILD <= 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING RP-CHILD RP-TYPE
           IF RP-TYPE NOT = 3
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-GET-STRING" USING RP-CHILD RP-TMP-STR
             RP-SYS-CAP RP-TMP-LEN RP-JERR
           IF RP-JERR = SPACES AND RP-TMP-LEN <= 256
              MOVE 1 TO P-PREF-PRESENT
              MOVE RP-TMP-LEN TO P-PREF-LEN
              IF RP-TMP-LEN > 0
                 MOVE RP-TMP-STR(1:RP-TMP-LEN)
                   TO P-PREF-TEXT(1:RP-TMP-LEN)
              END-IF
           END-IF.

       RP-EXTRACT-DEL.
           MOVE "delegate_roles" TO RP-KEY
           MOVE 14 TO RP-KEYLEN
           CALL "JSON-FIND" USING RP-ROOT RP-KEY RP-KEYLEN RP-CHILD
           IF RP-CHILD <= 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING RP-CHILD RP-TYPE
           IF RP-TYPE NOT = 2
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-ARRAY-COUNT" USING RP-CHILD RP-CNT
           IF RP-CNT > 64
              MOVE 64 TO RP-CNT
           END-IF
           PERFORM VARYING RP-I FROM 1 BY 1 UNTIL RP-I > RP-CNT
              CALL "JSON-ARRAY-AT" USING RP-CHILD RP-I RP-ITEM
              CALL "JSON-GET-STRING" USING RP-ITEM RP-TMP-STR
                RP-SYS-CAP RP-TMP-LEN RP-JERR
              IF RP-JERR = SPACES AND RP-TMP-LEN <= 256
                 ADD 1 TO P-DEL-COUNT
                 MOVE RP-TMP-LEN TO P-DEL-LEN(P-DEL-COUNT)
                 IF RP-TMP-LEN > 0
                    MOVE RP-TMP-STR(1:RP-TMP-LEN)
                      TO P-DEL-TEXT(P-DEL-COUNT)(1:RP-TMP-LEN)
                 END-IF
              END-IF
           END-PERFORM.

       RP-EXTRACT-AUTO.
           MOVE "auto_delegate" TO RP-KEY
           MOVE 13 TO RP-KEYLEN
           CALL "JSON-FIND" USING RP-ROOT RP-KEY RP-KEYLEN RP-CHILD
           IF RP-CHILD <= 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-GET-BOOL" USING RP-CHILD RP-VAL RP-OK
           IF RP-OK = 1
              MOVE RP-VAL TO P-AUTO
           END-IF.

       RP-EXTRACT-ALLOW.
           MOVE "allow_project_roles" TO RP-KEY
           MOVE 19 TO RP-KEYLEN
           CALL "JSON-FIND" USING RP-ROOT RP-KEY RP-KEYLEN RP-CHILD
           IF RP-CHILD <= 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING RP-CHILD RP-TYPE
           IF RP-TYPE NOT = 2
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-ARRAY-COUNT" USING RP-CHILD RP-CNT
           IF RP-CNT > 64
              MOVE 64 TO RP-CNT
           END-IF
           PERFORM VARYING RP-I FROM 1 BY 1 UNTIL RP-I > RP-CNT
              CALL "JSON-ARRAY-AT" USING RP-CHILD RP-I RP-ITEM
              CALL "JSON-GET-STRING" USING RP-ITEM RP-TMP-STR
                RP-SYS-CAP RP-TMP-LEN RP-JERR
              IF RP-JERR = SPACES AND RP-TMP-LEN <= 256
                 ADD 1 TO P-ALLOW-COUNT
                 MOVE RP-TMP-LEN TO P-ALLOW-LEN(P-ALLOW-COUNT)
                 IF RP-TMP-LEN > 0
                    MOVE RP-TMP-STR(1:RP-TMP-LEN)
                      TO P-ALLOW-TEXT(P-ALLOW-COUNT)
                        (1:RP-TMP-LEN)
                 END-IF
              END-IF
           END-PERFORM.

       RP-EXTRACT-SUB.
           MOVE "subagents" TO RP-KEY
           MOVE 9 TO RP-KEYLEN
           CALL "JSON-FIND" USING RP-ROOT RP-KEY RP-KEYLEN RP-CHILD
           IF RP-CHILD <= 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING RP-CHILD RP-TYPE
           IF RP-TYPE NOT = 2
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO P-SUB-PRESENT
           CALL "JSON-ARRAY-COUNT" USING RP-CHILD RP-CNT
           IF RP-CNT > 64
              MOVE 64 TO RP-CNT
           END-IF
           PERFORM VARYING RP-I FROM 1 BY 1 UNTIL RP-I > RP-CNT
              CALL "JSON-ARRAY-AT" USING RP-CHILD RP-I RP-ITEM
              CALL "JSON-GET-STRING" USING RP-ITEM RP-TMP-STR
                RP-SYS-CAP RP-TMP-LEN RP-JERR
              IF RP-JERR = SPACES AND RP-TMP-LEN <= 256
                 ADD 1 TO P-SUB-COUNT
                 MOVE RP-TMP-LEN TO P-SUB-LEN(P-SUB-COUNT)
                 IF RP-TMP-LEN > 0
                    MOVE RP-TMP-STR(1:RP-TMP-LEN)
                      TO P-SUB-TEXT(P-SUB-COUNT)(1:RP-TMP-LEN)
                 END-IF
              END-IF
           END-PERFORM.

       RP-EXTRACT-SYS.
           MOVE "system_prompt" TO RP-KEY
           MOVE 13 TO RP-KEYLEN
           CALL "JSON-FIND" USING RP-ROOT RP-KEY RP-KEYLEN RP-CHILD
           IF RP-CHILD <= 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING RP-CHILD RP-TYPE
           IF RP-TYPE NOT = 3
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-GET-STRING" USING RP-CHILD RP-TMP-STR
             RP-SYS-CAP RP-TMP-LEN RP-JERR
           IF RP-JERR = SPACES AND RP-TMP-LEN > 0 AND
              RP-TMP-LEN <= RP-SYS-CAP
              MOVE 1 TO P-SYS-PRESENT
              MOVE RP-TMP-LEN TO P-SYS-LEN
              MOVE RP-TMP-STR(1:RP-TMP-LEN)
                TO P-SYS-TEXT(1:RP-TMP-LEN)
           END-IF.

       RP-EXTRACT-VIEW.
           MOVE "view" TO RP-KEY
           MOVE 4 TO RP-KEYLEN
           CALL "JSON-FIND" USING RP-ROOT RP-KEY RP-KEYLEN RP-CHILD
           IF RP-CHILD <= 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING RP-CHILD RP-TYPE
           IF RP-TYPE NOT = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO P-VIEW-PRESENT
           MOVE RP-CHILD TO RP-PARENT
           MOVE "read" TO RP-KEY
           MOVE 4 TO RP-KEYLEN
           CALL "JSON-FIND" USING RP-PARENT RP-KEY RP-KEYLEN
             RP-CHILD
           IF RP-CHILD > 0
              CALL "JSON-TYPE" USING RP-CHILD RP-TYPE
              IF RP-TYPE = 2
                 CALL "JSON-ARRAY-COUNT" USING RP-CHILD RP-CNT
                 IF RP-CNT > 32
                    MOVE 32 TO RP-CNT
                 END-IF
                 PERFORM VARYING RP-I FROM 1 BY 1
                    UNTIL RP-I > RP-CNT
                    CALL "JSON-ARRAY-AT" USING RP-CHILD RP-I
                      RP-ITEM
                    CALL "JSON-GET-STRING" USING RP-ITEM
                      RP-TMP-STR RP-SYS-CAP RP-TMP-LEN RP-JERR
                    IF RP-JERR = SPACES AND RP-TMP-LEN <= 4096
                       ADD 1 TO P-VREAD-COUNT
                       MOVE RP-TMP-LEN
                         TO P-VREAD-LEN(P-VREAD-COUNT)
                       IF RP-TMP-LEN > 0
                          MOVE RP-TMP-STR(1:RP-TMP-LEN)
                            TO P-VREAD-TEXT(P-VREAD-COUNT)
                              (1:RP-TMP-LEN)
                       END-IF
                    END-IF
                 END-PERFORM
              END-IF
           END-IF
           MOVE "write" TO RP-KEY
           MOVE 5 TO RP-KEYLEN
           CALL "JSON-FIND" USING RP-PARENT RP-KEY RP-KEYLEN
             RP-CHILD
           IF RP-CHILD > 0
              CALL "JSON-TYPE" USING RP-CHILD RP-TYPE
              IF RP-TYPE = 2
                 CALL "JSON-ARRAY-COUNT" USING RP-CHILD RP-CNT
                 IF RP-CNT > 32
                    MOVE 32 TO RP-CNT
                 END-IF
                 PERFORM VARYING RP-I FROM 1 BY 1
                    UNTIL RP-I > RP-CNT
                    CALL "JSON-ARRAY-AT" USING RP-CHILD RP-I
                      RP-ITEM
                    CALL "JSON-GET-STRING" USING RP-ITEM
                      RP-TMP-STR RP-SYS-CAP RP-TMP-LEN RP-JERR
                    IF RP-JERR = SPACES AND RP-TMP-LEN <= 4096
                       ADD 1 TO P-VWRITE-COUNT
                       MOVE RP-TMP-LEN
                         TO P-VWRITE-LEN(P-VWRITE-COUNT)
                       IF RP-TMP-LEN > 0
                          MOVE RP-TMP-STR(1:RP-TMP-LEN)
                            TO P-VWRITE-TEXT(P-VWRITE-COUNT)
                              (1:RP-TMP-LEN)
                       END-IF
                    END-IF
                 END-PERFORM
              END-IF
           END-IF
           MOVE "timeout_seconds" TO RP-KEY
           MOVE 15 TO RP-KEYLEN
           CALL "JSON-FIND" USING RP-PARENT RP-KEY RP-KEYLEN
             RP-CHILD
           IF RP-CHILD > 0
              CALL "JSON-GET-INT" USING RP-CHILD RP-VAL RP-OK
              IF RP-OK = 1
                 MOVE RP-VAL TO P-VTIMEOUT
              END-IF
           END-IF
           MOVE "max_output_bytes" TO RP-KEY
           MOVE 16 TO RP-KEYLEN
           CALL "JSON-FIND" USING RP-PARENT RP-KEY RP-KEYLEN
             RP-CHILD
           IF RP-CHILD > 0
              CALL "JSON-GET-INT" USING RP-CHILD RP-VAL RP-OK
              IF RP-OK = 1
                 MOVE RP-VAL TO P-VMAXOUT
              END-IF
           END-IF.

       RP-EXTRACT-LIMITS.
           MOVE "limits" TO RP-KEY
           MOVE 6 TO RP-KEYLEN
           CALL "JSON-FIND" USING RP-ROOT RP-KEY RP-KEYLEN RP-CHILD
           IF RP-CHILD <= 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING RP-CHILD RP-TYPE
           IF RP-TYPE NOT = 1
              EXIT PARAGRAPH
           END-IF
           MOVE RP-CHILD TO RP-PARENT
           MOVE "max_requests" TO RP-KEY
           MOVE 12 TO RP-KEYLEN
           CALL "JSON-FIND" USING RP-PARENT RP-KEY RP-KEYLEN
             RP-CHILD
           IF RP-CHILD > 0
              CALL "JSON-GET-INT" USING RP-CHILD RP-VAL RP-OK
              IF RP-OK = 1
                 MOVE RP-VAL TO P-LIM-REQ
              END-IF
           END-IF
           MOVE "max_tool_calls" TO RP-KEY
           MOVE 14 TO RP-KEYLEN
           CALL "JSON-FIND" USING RP-PARENT RP-KEY RP-KEYLEN
             RP-CHILD
           IF RP-CHILD > 0
              CALL "JSON-GET-INT" USING RP-CHILD RP-VAL RP-OK
              IF RP-OK = 1
                 MOVE RP-VAL TO P-LIM-TOOL
              END-IF
           END-IF
           MOVE "max_wall_seconds" TO RP-KEY
           MOVE 16 TO RP-KEYLEN
           CALL "JSON-FIND" USING RP-PARENT RP-KEY RP-KEYLEN
             RP-CHILD
           IF RP-CHILD > 0
              CALL "JSON-GET-INT" USING RP-CHILD RP-VAL RP-OK
              IF RP-OK = 1
                 MOVE RP-VAL TO P-LIM-WALL
              END-IF
           END-IF.

       RP-SAVE-SLOT.
           MOVE P-FROM TO SN-FROM(RP-SLOT)
           MOVE P-FROM-LEN TO SN-FROM-LEN(RP-SLOT)
           MOVE P-FILE-COUNT TO SN-FILE-COUNT(RP-SLOT)
           COMPUTE RP-BASE = (RP-SLOT - 1) * 8
           PERFORM VARYING RP-I FROM 1 BY 1 UNTIL RP-I > 8
              COMPUTE RP-IDX = RP-BASE + RP-I
              MOVE SPACES TO SN-FILE-TEXT(RP-IDX)
              MOVE 0 TO SN-FILE-LEN(RP-IDX)
           END-PERFORM
           PERFORM VARYING RP-I FROM 1 BY 1
              UNTIL RP-I > P-FILE-COUNT
              COMPUTE RP-IDX = RP-BASE + RP-I
              MOVE P-FILE-LEN(RP-I) TO SN-FILE-LEN(RP-IDX)
              IF P-FILE-LEN(RP-I) > 0
                 MOVE P-FILE-TEXT(RP-I)(1:P-FILE-LEN(RP-I))
                   TO SN-FILE-TEXT(RP-IDX)(1:P-FILE-LEN(RP-I))
              END-IF
           END-PERFORM
           MOVE P-ROUTE-COUNT TO SN-ROUTE-COUNT(RP-SLOT)
           COMPUTE RP-BASE = (RP-SLOT - 1) * 64
           PERFORM VARYING RP-I FROM 1 BY 1 UNTIL RP-I > 64
              COMPUTE RP-IDX = RP-BASE + RP-I
              MOVE SPACES TO SN-ROUTE-TEXT(RP-IDX)
              MOVE 0 TO SN-ROUTE-LEN(RP-IDX)
           END-PERFORM
           PERFORM VARYING RP-I FROM 1 BY 1
              UNTIL RP-I > P-ROUTE-COUNT
              COMPUTE RP-IDX = RP-BASE + RP-I
              MOVE P-ROUTE-LEN(RP-I) TO SN-ROUTE-LEN(RP-IDX)
              IF P-ROUTE-LEN(RP-I) > 0
                 MOVE P-ROUTE-TEXT(RP-I)(1:P-ROUTE-LEN(RP-I))
                   TO SN-ROUTE-TEXT(RP-IDX)
                     (1:P-ROUTE-LEN(RP-I))
              END-IF
           END-PERFORM
           MOVE P-PREF-PRESENT TO SN-PREF-PRESENT(RP-SLOT)
           MOVE SPACES TO SN-PREF-TEXT(RP-SLOT)
           MOVE P-PREF-LEN TO SN-PREF-LEN(RP-SLOT)
           IF P-PREF-PRESENT = 1 AND P-PREF-LEN > 0
              MOVE P-PREF-TEXT(1:P-PREF-LEN)
                TO SN-PREF-TEXT(RP-SLOT)(1:P-PREF-LEN)
           END-IF
           MOVE P-DEL-COUNT TO SN-DEL-COUNT(RP-SLOT)
           COMPUTE RP-BASE = (RP-SLOT - 1) * 64
           PERFORM VARYING RP-I FROM 1 BY 1 UNTIL RP-I > 64
              COMPUTE RP-IDX = RP-BASE + RP-I
              MOVE SPACES TO SN-DEL-TEXT(RP-IDX)
              MOVE 0 TO SN-DEL-LEN(RP-IDX)
           END-PERFORM
           PERFORM VARYING RP-I FROM 1 BY 1
              UNTIL RP-I > P-DEL-COUNT
              COMPUTE RP-IDX = RP-BASE + RP-I
              MOVE P-DEL-LEN(RP-I) TO SN-DEL-LEN(RP-IDX)
              IF P-DEL-LEN(RP-I) > 0
                 MOVE P-DEL-TEXT(RP-I)(1:P-DEL-LEN(RP-I))
                   TO SN-DEL-TEXT(RP-IDX)(1:P-DEL-LEN(RP-I))
              END-IF
           END-PERFORM
           MOVE P-AUTO TO SN-AUTO(RP-SLOT)
           MOVE P-ALLOW-COUNT TO SN-ALLOW-COUNT(RP-SLOT)
           COMPUTE RP-BASE = (RP-SLOT - 1) * 64
           PERFORM VARYING RP-I FROM 1 BY 1 UNTIL RP-I > 64
              COMPUTE RP-IDX = RP-BASE + RP-I
              MOVE SPACES TO SN-ALLOW-TEXT(RP-IDX)
              MOVE 0 TO SN-ALLOW-LEN(RP-IDX)
           END-PERFORM
           PERFORM VARYING RP-I FROM 1 BY 1
              UNTIL RP-I > P-ALLOW-COUNT
              COMPUTE RP-IDX = RP-BASE + RP-I
              MOVE P-ALLOW-LEN(RP-I) TO SN-ALLOW-LEN(RP-IDX)
              IF P-ALLOW-LEN(RP-I) > 0
                 MOVE P-ALLOW-TEXT(RP-I)(1:P-ALLOW-LEN(RP-I))
                   TO SN-ALLOW-TEXT(RP-IDX)
                     (1:P-ALLOW-LEN(RP-I))
              END-IF
           END-PERFORM
           MOVE P-SUB-PRESENT TO SN-SUB-PRESENT(RP-SLOT)
           MOVE P-SUB-COUNT TO SN-SUB-COUNT(RP-SLOT)
           COMPUTE RP-BASE = (RP-SLOT - 1) * 64
           PERFORM VARYING RP-I FROM 1 BY 1 UNTIL RP-I > 64
              COMPUTE RP-IDX = RP-BASE + RP-I
              MOVE SPACES TO SN-SUB-TEXT(RP-IDX)
              MOVE 0 TO SN-SUB-LEN(RP-IDX)
           END-PERFORM
           PERFORM VARYING RP-I FROM 1 BY 1
              UNTIL RP-I > P-SUB-COUNT
              COMPUTE RP-IDX = RP-BASE + RP-I
              MOVE P-SUB-LEN(RP-I) TO SN-SUB-LEN(RP-IDX)
              IF P-SUB-LEN(RP-I) > 0
                 MOVE P-SUB-TEXT(RP-I)(1:P-SUB-LEN(RP-I))
                   TO SN-SUB-TEXT(RP-IDX)(1:P-SUB-LEN(RP-I))
              END-IF
           END-PERFORM
           MOVE P-SYS-PRESENT TO SN-SYS-PRESENT(RP-SLOT)
           MOVE P-SYS-LEN TO SN-SYS-LEN(RP-SLOT)
           IF P-SYS-PRESENT = 1 AND P-SYS-LEN > 0
              MOVE P-SYS-TEXT(1:P-SYS-LEN)
                TO SN-SYS-TEXT(RP-SLOT)(1:P-SYS-LEN)
           END-IF
           MOVE P-VIEW-PRESENT TO SN-VIEW-PRESENT(RP-SLOT)
           MOVE P-VREAD-COUNT TO SN-VREAD-COUNT(RP-SLOT)
           COMPUTE RP-BASE = (RP-SLOT - 1) * 32
           PERFORM VARYING RP-I FROM 1 BY 1 UNTIL RP-I > 32
              COMPUTE RP-IDX = RP-BASE + RP-I
              MOVE SPACES TO SN-VREAD-TEXT(RP-IDX)
              MOVE 0 TO SN-VREAD-LEN(RP-IDX)
              MOVE SPACES TO SN-VWRITE-TEXT(RP-IDX)
              MOVE 0 TO SN-VWRITE-LEN(RP-IDX)
           END-PERFORM
           PERFORM VARYING RP-I FROM 1 BY 1
              UNTIL RP-I > P-VREAD-COUNT
              COMPUTE RP-IDX = RP-BASE + RP-I
              MOVE P-VREAD-LEN(RP-I) TO SN-VREAD-LEN(RP-IDX)
              IF P-VREAD-LEN(RP-I) > 0
                 MOVE P-VREAD-TEXT(RP-I)(1:P-VREAD-LEN(RP-I))
                   TO SN-VREAD-TEXT(RP-IDX)
                     (1:P-VREAD-LEN(RP-I))
              END-IF
           END-PERFORM
           MOVE P-VWRITE-COUNT TO SN-VWRITE-COUNT(RP-SLOT)
           PERFORM VARYING RP-I FROM 1 BY 1
              UNTIL RP-I > P-VWRITE-COUNT
              COMPUTE RP-IDX = RP-BASE + RP-I
              MOVE P-VWRITE-LEN(RP-I) TO SN-VWRITE-LEN(RP-IDX)
              IF P-VWRITE-LEN(RP-I) > 0
                 MOVE P-VWRITE-TEXT(RP-I)
                   (1:P-VWRITE-LEN(RP-I))
                   TO SN-VWRITE-TEXT(RP-IDX)
                     (1:P-VWRITE-LEN(RP-I))
              END-IF
           END-PERFORM
           MOVE P-VTIMEOUT TO SN-VTIMEOUT(RP-SLOT)
           MOVE P-VMAXOUT TO SN-VMAXOUT(RP-SLOT)
           MOVE P-LIM-REQ TO SN-LIM-REQ(RP-SLOT)
           MOVE P-LIM-TOOL TO SN-LIM-TOOL(RP-SLOT)
           MOVE P-LIM-WALL TO SN-LIM-WALL(RP-SLOT).

       RP-COPY-SLOT-1-TO-2.
           MOVE SN-FROM(1) TO SN-FROM(2)
           MOVE SN-FROM-LEN(1) TO SN-FROM-LEN(2)
           MOVE SN-FILE-COUNT(1) TO SN-FILE-COUNT(2)
           PERFORM VARYING RP-I FROM 1 BY 1 UNTIL RP-I > 8
              MOVE SN-FILE-TEXT(RP-I) TO SN-FILE-TEXT(8 + RP-I)
              MOVE SN-FILE-LEN(RP-I) TO SN-FILE-LEN(8 + RP-I)
           END-PERFORM
           MOVE SN-ROUTE-COUNT(1) TO SN-ROUTE-COUNT(2)
           PERFORM VARYING RP-I FROM 1 BY 1 UNTIL RP-I > 64
              MOVE SN-ROUTE-TEXT(RP-I) TO SN-ROUTE-TEXT(64 + RP-I)
              MOVE SN-ROUTE-LEN(RP-I) TO SN-ROUTE-LEN(64 + RP-I)
           END-PERFORM
           MOVE SN-PREF-PRESENT(1) TO SN-PREF-PRESENT(2)
           MOVE SN-PREF-TEXT(1) TO SN-PREF-TEXT(2)
           MOVE SN-PREF-LEN(1) TO SN-PREF-LEN(2)
           MOVE SN-DEL-COUNT(1) TO SN-DEL-COUNT(2)
           PERFORM VARYING RP-I FROM 1 BY 1 UNTIL RP-I > 64
              MOVE SN-DEL-TEXT(RP-I) TO SN-DEL-TEXT(64 + RP-I)
              MOVE SN-DEL-LEN(RP-I) TO SN-DEL-LEN(64 + RP-I)
           END-PERFORM
           MOVE SN-AUTO(1) TO SN-AUTO(2)
           MOVE SN-ALLOW-COUNT(1) TO SN-ALLOW-COUNT(2)
           PERFORM VARYING RP-I FROM 1 BY 1 UNTIL RP-I > 64
              MOVE SN-ALLOW-TEXT(RP-I) TO SN-ALLOW-TEXT(64 + RP-I)
              MOVE SN-ALLOW-LEN(RP-I) TO SN-ALLOW-LEN(64 + RP-I)
           END-PERFORM
           MOVE SN-SUB-PRESENT(1) TO SN-SUB-PRESENT(2)
           MOVE SN-SUB-COUNT(1) TO SN-SUB-COUNT(2)
           PERFORM VARYING RP-I FROM 1 BY 1 UNTIL RP-I > 64
              MOVE SN-SUB-TEXT(RP-I) TO SN-SUB-TEXT(64 + RP-I)
              MOVE SN-SUB-LEN(RP-I) TO SN-SUB-LEN(64 + RP-I)
           END-PERFORM
           MOVE SN-SYS-PRESENT(1) TO SN-SYS-PRESENT(2)
           MOVE SN-SYS-LEN(1) TO SN-SYS-LEN(2)
           IF SN-SYS-PRESENT(1) = 1 AND SN-SYS-LEN(1) > 0
              MOVE SN-SYS-TEXT(1)(1:SN-SYS-LEN(1))
                TO SN-SYS-TEXT(2)(1:SN-SYS-LEN(1))
           END-IF
           MOVE SN-VIEW-PRESENT(1) TO SN-VIEW-PRESENT(2)
           MOVE SN-VREAD-COUNT(1) TO SN-VREAD-COUNT(2)
           MOVE SN-VWRITE-COUNT(1) TO SN-VWRITE-COUNT(2)
           PERFORM VARYING RP-I FROM 1 BY 1 UNTIL RP-I > 32
              MOVE SN-VREAD-TEXT(RP-I) TO SN-VREAD-TEXT(32 + RP-I)
              MOVE SN-VREAD-LEN(RP-I) TO SN-VREAD-LEN(32 + RP-I)
              MOVE SN-VWRITE-TEXT(RP-I) TO SN-VWRITE-TEXT(32 + RP-I)
              MOVE SN-VWRITE-LEN(RP-I) TO SN-VWRITE-LEN(32 + RP-I)
           END-PERFORM
           MOVE SN-VTIMEOUT(1) TO SN-VTIMEOUT(2)
           MOVE SN-VMAXOUT(1) TO SN-VMAXOUT(2)
           MOVE SN-LIM-REQ(1) TO SN-LIM-REQ(2)
           MOVE SN-LIM-TOOL(1) TO SN-LIM-TOOL(2)
           MOVE SN-LIM-WALL(1) TO SN-LIM-WALL(2).

       RP-CHECK-DELEGATION.
           IF RP-SAME-ROLE = 0
              IF L-BY-USER = 0
                 IF SN-AUTO(2) = 0
                    PERFORM RP-ERR-ROLE-SELECTION
                 ELSE
                    MOVE 2 TO RP-M-SLOT
                    MOVE RP-ROLE-NAME TO RP-M-NEEDLE
                    MOVE RP-ROLE-NAMELEN TO RP-M-NEEDLELEN
                    PERFORM RP-MEMBER-DELEGATE
                    IF RP-M-FOUND = 0
                       PERFORM RP-ERR-ROLE-NOT-ALLOWED
                    END-IF
                 END-IF
              END-IF
              IF RP-FAIL = 0 AND SN-FROM(1) = "project"
                 PERFORM RP-CHECK-PROJECT-OPTIN
              END-IF
           END-IF
           IF RP-FAIL = 0
              PERFORM RP-CHECK-ROUTES
           END-IF.

       RP-CHECK-ROUTES.
           IF RP-SAME-ROLE = 0
              MOVE 1 TO RP-M-SLOT
              MOVE RP-ROUTE-NAME TO RP-M-NEEDLE
              MOVE RP-ROUTE-NAMELEN TO RP-M-NEEDLELEN
              PERFORM RP-MEMBER-ROUTES
              IF RP-M-FOUND = 0
                 PERFORM RP-ERR-ROUTE-ROLE
              END-IF
           END-IF
           IF RP-FAIL = 0
              MOVE 2 TO RP-M-SLOT
              MOVE RP-ROUTE-NAME TO RP-M-NEEDLE
              MOVE RP-ROUTE-NAMELEN TO RP-M-NEEDLELEN
              PERFORM RP-MEMBER-ROUTES
              IF RP-M-FOUND = 0
                 PERFORM RP-ERR-ROUTE-LEAD
              END-IF
           END-IF
           IF RP-FAIL = 0 AND L-ROUTE-EXPLICIT = 0
              IF SN-SUB-PRESENT(2) = 1
                 MOVE 2 TO RP-M-SLOT
                 MOVE RP-ROUTE-NAME TO RP-M-NEEDLE
                 MOVE RP-ROUTE-NAMELEN TO RP-M-NEEDLELEN
                 PERFORM RP-MEMBER-SUBAGENTS
                 IF RP-M-FOUND = 0
                    PERFORM RP-ERR-ROUTE-SUBAGENTS
                 END-IF
              ELSE
                 MOVE 0 TO RP-ROUTE-ALLOWED
                 IF RP-BILLING-LEN = 5 AND
                    RP-BILLING(1:5) = "local"
                    MOVE 1 TO RP-ROUTE-ALLOWED
                 ELSE
                    IF SN-PREF-PRESENT(2) = 1
                       IF RP-ROUTE-NAMELEN =
                          SN-PREF-LEN(2)
                          IF RP-ROUTE-NAMELEN = 0
                             MOVE 1 TO RP-ROUTE-ALLOWED
                          ELSE
                             IF RP-ROUTE-NAME
                                (1:RP-ROUTE-NAMELEN) =
                                SN-PREF-TEXT(2)
                                (1:RP-ROUTE-NAMELEN)
                                MOVE 1 TO RP-ROUTE-ALLOWED
                             END-IF
                          END-IF
                       END-IF
                    ELSE
                       IF SN-ROUTE-COUNT(2) > 0
                          IF RP-ROUTE-NAMELEN =
                             SN-ROUTE-LEN(65)
                             IF RP-ROUTE-NAMELEN = 0
                                MOVE 1 TO RP-ROUTE-ALLOWED
                             ELSE
                                IF RP-ROUTE-NAME
                                   (1:RP-ROUTE-NAMELEN) =
                                   SN-ROUTE-TEXT(65)
                                   (1:RP-ROUTE-NAMELEN)
                                   MOVE 1 TO RP-ROUTE-ALLOWED
                                END-IF
                             END-IF
                          END-IF
                       END-IF
                    END-IF
                 END-IF
                 IF RP-ROUTE-ALLOWED = 0
                    PERFORM RP-ERR-ROUTE-SUBAGENTS
                 END-IF
              END-IF
           END-IF.

       RP-MEMBER-ROUTES.
           MOVE 0 TO RP-M-FOUND
           COMPUTE RP-BASE = (RP-M-SLOT - 1) * 64
           PERFORM VARYING RP-I FROM 1 BY 1 UNTIL
              RP-I > SN-ROUTE-COUNT(RP-M-SLOT) OR RP-M-FOUND = 1
              COMPUTE RP-IDX = RP-BASE + RP-I
              IF SN-ROUTE-LEN(RP-IDX) = RP-M-NEEDLELEN
                 IF RP-M-NEEDLELEN = 0
                    MOVE 1 TO RP-M-FOUND
                 ELSE
                    IF SN-ROUTE-TEXT(RP-IDX)
                       (1:RP-M-NEEDLELEN) =
                       RP-M-NEEDLE(1:RP-M-NEEDLELEN)
                       MOVE 1 TO RP-M-FOUND
                    END-IF
                 END-IF
              END-IF
           END-PERFORM.

       RP-MEMBER-DELEGATE.
           MOVE 0 TO RP-M-FOUND
           COMPUTE RP-BASE = (RP-M-SLOT - 1) * 64
           PERFORM VARYING RP-I FROM 1 BY 1 UNTIL
              RP-I > SN-DEL-COUNT(RP-M-SLOT) OR RP-M-FOUND = 1
              COMPUTE RP-IDX = RP-BASE + RP-I
              IF SN-DEL-LEN(RP-IDX) = RP-M-NEEDLELEN
                 IF RP-M-NEEDLELEN = 0
                    MOVE 1 TO RP-M-FOUND
                 ELSE
                    IF SN-DEL-TEXT(RP-IDX)
                       (1:RP-M-NEEDLELEN) =
                       RP-M-NEEDLE(1:RP-M-NEEDLELEN)
                       MOVE 1 TO RP-M-FOUND
                    END-IF
                 END-IF
              END-IF
           END-PERFORM.

       RP-MEMBER-SUBAGENTS.
           MOVE 0 TO RP-M-FOUND
           COMPUTE RP-BASE = (RP-M-SLOT - 1) * 64
           PERFORM VARYING RP-I FROM 1 BY 1 UNTIL
              RP-I > SN-SUB-COUNT(RP-M-SLOT) OR RP-M-FOUND = 1
              COMPUTE RP-IDX = RP-BASE + RP-I
              IF SN-SUB-LEN(RP-IDX) = RP-M-NEEDLELEN
                 IF RP-M-NEEDLELEN = 0
                    MOVE 1 TO RP-M-FOUND
                 ELSE
                    IF SN-SUB-TEXT(RP-IDX)
                       (1:RP-M-NEEDLELEN) =
                       RP-M-NEEDLE(1:RP-M-NEEDLELEN)
                       MOVE 1 TO RP-M-FOUND
                    END-IF
                 END-IF
              END-IF
           END-PERFORM.

       RP-CHECK-PROJECT-OPTIN.
           MOVE 0 TO RP-OPTIN RP-PROJ-ROOT-FOUND
           MOVE 0 TO RP-PROJ-ROOT-LEN RP-PROJ-ROOT-POS
           PERFORM VARYING RP-I FROM 1 BY 1 UNTIL
              RP-I > SN-FILE-COUNT(1) OR RP-PROJ-ROOT-FOUND = 1
              MOVE SN-FILE-LEN(RP-I) TO RP-TMP-PATHLEN
              IF RP-TMP-PATHLEN >= 14
                 PERFORM VARYING RP-J FROM 1 BY 1 UNTIL
                    RP-J > RP-TMP-PATHLEN - 13 OR
                    RP-PROJ-ROOT-FOUND = 1
                    IF SN-FILE-TEXT(RP-I)(RP-J:14) =
                       "/.skein/roles/"
                       MOVE 1 TO RP-PROJ-ROOT-FOUND
                       MOVE RP-J TO RP-PROJ-ROOT-POS
                    END-IF
                 END-PERFORM
              END-IF
              IF RP-PROJ-ROOT-FOUND = 1
                 IF RP-PROJ-ROOT-POS = 1
                    MOVE "/" TO RP-PROJ-ROOT
                    MOVE 1 TO RP-PROJ-ROOT-LEN
                 ELSE
                    COMPUTE RP-PROJ-ROOT-LEN =
                       RP-PROJ-ROOT-POS - 1
                    MOVE SN-FILE-TEXT(RP-I)
                      (1:RP-PROJ-ROOT-LEN)
                      TO RP-PROJ-ROOT(1:RP-PROJ-ROOT-LEN)
                 END-IF
              END-IF
           END-PERFORM
           IF RP-PROJ-ROOT-FOUND = 1
              CALL "sp_realpath" USING RP-PROJ-ROOT
                RP-PROJ-ROOT-LEN RP-REAL RP-REALMAX
                RP-REALLEN RETURNING RP-RC
              IF RP-RC NOT = 0
                 MOVE 0 TO RP-PROJ-ROOT-FOUND
              ELSE
                 MOVE RP-REAL(1:RP-REALLEN)
                   TO RP-PROJ-ROOT-REAL(1:RP-REALLEN)
                 MOVE RP-REALLEN TO RP-PROJ-ROOT-REALLEN
              END-IF
           END-IF
           IF RP-PROJ-ROOT-FOUND = 1
              COMPUTE RP-BASE = 64
              PERFORM VARYING RP-I FROM 1 BY 1 UNTIL
                 RP-I > SN-ALLOW-COUNT(2) OR RP-OPTIN = 1
                 COMPUTE RP-IDX = RP-BASE + RP-I
                 MOVE SPACES TO RP-ENTRY
                 IF SN-ALLOW-LEN(RP-IDX) > 0
                    MOVE SN-ALLOW-TEXT(RP-IDX)
                      (1:SN-ALLOW-LEN(RP-IDX))
                      TO RP-ENTRY(1:SN-ALLOW-LEN(RP-IDX))
                 END-IF
                 MOVE SN-ALLOW-LEN(RP-IDX) TO RP-ENTRYLEN
                 PERFORM RP-OPTIN-ENTRY
              END-PERFORM
           END-IF
           IF RP-OPTIN = 0
              PERFORM RP-ERR-PROJECT-OPTIN
           END-IF.

       RP-OPTIN-ENTRY.
           MOVE 0 TO RP-COLON
           PERFORM VARYING RP-J FROM RP-ENTRYLEN BY -1 UNTIL
              RP-J < 1 OR RP-COLON > 0
              IF RP-ENTRY(RP-J:1) = ":"
                 MOVE RP-J TO RP-COLON
              END-IF
           END-PERFORM
           IF RP-COLON > 1 AND RP-COLON < RP-ENTRYLEN
              COMPUTE RP-DIRLEN = RP-COLON - 1
              COMPUTE RP-NAMELEN = RP-ENTRYLEN - RP-COLON
              IF RP-ENTRY(1:1) = "/"
                 IF RP-NAMELEN = RP-ROLE-NAMELEN
                    IF RP-NAMELEN = 0
                       MOVE 1 TO RP-OPTIN
                    ELSE
                       IF RP-ENTRY(RP-COLON + 1:RP-NAMELEN)
                          = RP-ROLE-NAME(1:RP-NAMELEN)
                          MOVE SPACES TO RP-DIRBUF
                          IF RP-DIRLEN > 0
                             MOVE RP-ENTRY(1:RP-DIRLEN)
                               TO RP-DIRBUF(1:RP-DIRLEN)
                          END-IF
                          CALL "sp_realpath" USING RP-DIRBUF
                            RP-DIRLEN RP-REAL RP-REALMAX
                            RP-REALLEN RETURNING RP-RC
                          IF RP-RC = 0
                             IF RP-REALLEN =
                                RP-PROJ-ROOT-REALLEN
                                IF RP-REALLEN = 0 OR
                                   RP-REAL(1:RP-REALLEN) =
                                   RP-PROJ-ROOT-REAL
                                   (1:RP-REALLEN)
                                   MOVE 1 TO RP-OPTIN
                                END-IF
                             END-IF
                          END-IF
                       END-IF
                    END-IF
                 END-IF
              END-IF
           END-IF.

       RP-EFFECTIVE-VIEW.
           MOVE 0 TO RP-EFF-VIEW-PRESENT
           MOVE 0 TO RP-EFF-READ-COUNT RP-EFF-WRITE-COUNT
           IF SN-VIEW-PRESENT(1) = 0
              IF L-CHANGES NOT = 0
                 IF RP-SAME-ROLE = 0
                    PERFORM RP-ERR-NO-WRITE
                 ELSE
                    PERFORM RP-ERR-CHANGES-WRITE
                 END-IF
              END-IF
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO RP-V-SLOT
           PERFORM RP-PREP-VIEW
           IF RP-FAIL NOT = 0
              EXIT PARAGRAPH
           END-IF
           IF L-CHANGES NOT = 0 AND CV-WRITE-COUNT(1) = 0
              IF RP-SAME-ROLE = 0
                 PERFORM RP-ERR-NO-WRITE
              ELSE
                 PERFORM RP-ERR-CHANGES-WRITE
              END-IF
              EXIT PARAGRAPH
           END-IF
           IF RP-SAME-ROLE = 0
              IF SN-VIEW-PRESENT(2) = 1
                 MOVE 2 TO RP-V-SLOT
                 PERFORM RP-PREP-VIEW
              ELSE
                 MOVE 0 TO CV-PRESENT(2)
                 MOVE 0 TO CV-READ-COUNT(2) CV-WRITE-COUNT(2)
              END-IF
           ELSE
              MOVE 1 TO CV-PRESENT(2)
              MOVE CV-TIMEOUT(1) TO CV-TIMEOUT(2)
              MOVE CV-MAXOUT(1) TO CV-MAXOUT(2)
           END-IF
           IF RP-FAIL NOT = 0
              EXIT PARAGRAPH
           END-IF
           IF RP-SAME-ROLE = 0
              PERFORM RP-INTERSECT-READS
              IF RP-FAIL = 0 AND RP-EFF-READ-COUNT = 0
                 PERFORM RP-ERR-NO-READ
              END-IF
              IF RP-FAIL = 0
                 IF L-CHANGES = 0
                    MOVE 0 TO RP-EFF-WRITE-COUNT
                 ELSE
                    PERFORM RP-INTERSECT-WRITES
                    IF RP-FAIL = 0 AND
                       RP-EFF-WRITE-COUNT = 0
                       PERFORM RP-ERR-NO-WRITE
                    END-IF
                 END-IF
              END-IF
           ELSE
              PERFORM RP-COPY-EFF-READS-1
              IF L-CHANGES = 0
                 MOVE 0 TO RP-EFF-WRITE-COUNT
              ELSE
                 IF CV-WRITE-COUNT(1) = 0
                    PERFORM RP-ERR-CHANGES-WRITE
                 ELSE
                    PERFORM RP-COPY-EFF-WRITES-1
                 END-IF
              END-IF
           END-IF
           IF RP-FAIL = 0
              MOVE CV-TIMEOUT(1) TO RP-EFF-TIMEOUT
              MOVE CV-MAXOUT(1) TO RP-EFF-MAXOUT
              IF CV-PRESENT(2) = 1
                 IF CV-TIMEOUT(2) < RP-EFF-TIMEOUT
                    MOVE CV-TIMEOUT(2) TO RP-EFF-TIMEOUT
                 END-IF
                 IF CV-MAXOUT(2) < RP-EFF-MAXOUT
                    MOVE CV-MAXOUT(2) TO RP-EFF-MAXOUT
                 END-IF
              END-IF
              MOVE 1 TO RP-EFF-VIEW-PRESENT
           END-IF.

       RP-PREP-VIEW.
           COMPUTE RP-SRC-BASE = (RP-V-SLOT - 1) * 32
           COMPUTE RP-DST-BASE = (RP-V-SLOT - 1) * 32
           MOVE 0 TO CV-PRESENT(RP-V-SLOT)
           MOVE 0 TO CV-READ-COUNT(RP-V-SLOT)
           MOVE 0 TO CV-WRITE-COUNT(RP-V-SLOT)
           PERFORM VARYING RP-I FROM 1 BY 1 UNTIL RP-I > 32
              COMPUTE RP-IDX = RP-DST-BASE + RP-I
              MOVE SPACES TO CV-READ-TEXT(RP-IDX)
              MOVE 0 TO CV-READ-LEN(RP-IDX)
              MOVE SPACES TO CV-WRITE-TEXT(RP-IDX)
              MOVE 0 TO CV-WRITE-LEN(RP-IDX)
           END-PERFORM
           PERFORM VARYING RP-I FROM 1 BY 1 UNTIL
              RP-I > SN-VREAD-COUNT(RP-V-SLOT) OR RP-FAIL = 1
              COMPUTE RP-IDX = RP-SRC-BASE + RP-I
              MOVE SPACES TO RP-V-RAW
              IF SN-VREAD-LEN(RP-IDX) > 0
                 MOVE SN-VREAD-TEXT(RP-IDX)
                   (1:SN-VREAD-LEN(RP-IDX))
                   TO RP-V-RAW(1:SN-VREAD-LEN(RP-IDX))
              END-IF
              MOVE SN-VREAD-LEN(RP-IDX) TO RP-V-RAWLEN
              IF RP-V-RAWLEN = 1 AND RP-V-RAW(1:1) = "."
                 PERFORM RP-CANON-HERE
                 IF RP-FAIL = 0
                    ADD 1 TO CV-READ-COUNT(RP-V-SLOT)
                    COMPUTE RP-IDX2 = RP-DST-BASE +
                       CV-READ-COUNT(RP-V-SLOT)
                    MOVE RP-HERE-REAL(1:RP-HERE-REALLEN)
                      TO CV-READ-TEXT(RP-IDX2)
                        (1:RP-HERE-REALLEN)
                    MOVE RP-HERE-REALLEN TO CV-READ-LEN(RP-IDX2)
                 END-IF
              ELSE
                 IF RP-V-RAWLEN < 1 OR
                    RP-V-RAW(1:1) NOT = "/"
                    PERFORM RP-ERR-READ-ABS
                 ELSE
                    CALL "sp_realpath" USING RP-V-RAW
                      RP-V-RAWLEN RP-REAL RP-REALMAX
                      RP-REALLEN RETURNING RP-RC
                    IF RP-RC NOT = 0
                       MOVE RP-RC TO RP-OS-ERRNO
                       PERFORM RP-BUILD-OS
                       PERFORM RP-ERR-VIEW-DIR
                    ELSE
                       CALL "sp_is_dir" USING RP-REAL
                         RP-REALLEN RP-ISDIR
                       IF RP-ISDIR NOT = 1
                          PERFORM RP-ERR-VIEW-NOTDIR
                       ELSE
                          ADD 1 TO CV-READ-COUNT(RP-V-SLOT)
                          COMPUTE RP-IDX2 = RP-DST-BASE +
                             CV-READ-COUNT(RP-V-SLOT)
                          MOVE RP-REAL(1:RP-REALLEN)
                            TO CV-READ-TEXT(RP-IDX2)
                              (1:RP-REALLEN)
                          MOVE RP-REALLEN
                            TO CV-READ-LEN(RP-IDX2)
                       END-IF
                    END-IF
                 END-IF
              END-IF
           END-PERFORM
           IF RP-FAIL = 0 AND CV-READ-COUNT(RP-V-SLOT) = 0
              PERFORM RP-ERR-READ-ABS
           END-IF
           PERFORM VARYING RP-I FROM 1 BY 1 UNTIL
              RP-I > SN-VWRITE-COUNT(RP-V-SLOT) OR RP-FAIL = 1
              COMPUTE RP-IDX = RP-SRC-BASE + RP-I
              MOVE SPACES TO RP-V-RAW
              IF SN-VWRITE-LEN(RP-IDX) > 0
                 MOVE SN-VWRITE-TEXT(RP-IDX)
                   (1:SN-VWRITE-LEN(RP-IDX))
                   TO RP-V-RAW(1:SN-VWRITE-LEN(RP-IDX))
              END-IF
              MOVE SN-VWRITE-LEN(RP-IDX) TO RP-V-RAWLEN
              IF RP-V-RAWLEN = 1 AND RP-V-RAW(1:1) = "."
                 PERFORM RP-CANON-HERE
                 IF RP-FAIL = 0
                    MOVE RP-HERE-REAL(1:RP-HERE-REALLEN)
                      TO RP-CB(1:RP-HERE-REALLEN)
                    MOVE RP-HERE-REALLEN TO RP-CBLEN
                    PERFORM RP-CHECK-WRITE-READS
                    IF RP-FAIL = 0
                       ADD 1 TO CV-WRITE-COUNT(RP-V-SLOT)
                       COMPUTE RP-IDX2 = RP-DST-BASE +
                          CV-WRITE-COUNT(RP-V-SLOT)
                       MOVE RP-CB(1:RP-CBLEN)
                         TO CV-WRITE-TEXT(RP-IDX2)(1:RP-CBLEN)
                       MOVE RP-CBLEN TO CV-WRITE-LEN(RP-IDX2)
                    END-IF
                 END-IF
              ELSE
                 IF RP-V-RAWLEN < 1 OR
                    RP-V-RAW(1:1) NOT = "/"
                    PERFORM RP-ERR-WRITE-INSIDE
                 ELSE
                    CALL "sp_realpath" USING RP-V-RAW
                      RP-V-RAWLEN RP-REAL RP-REALMAX
                      RP-REALLEN RETURNING RP-RC
                    IF RP-RC NOT = 0
                       MOVE RP-RC TO RP-OS-ERRNO
                       PERFORM RP-BUILD-OS
                       PERFORM RP-ERR-VIEW-DIR
                    ELSE
                       CALL "sp_is_dir" USING RP-REAL
                         RP-REALLEN RP-ISDIR
                       IF RP-ISDIR NOT = 1
                          PERFORM RP-ERR-VIEW-NOTDIR
                       ELSE
                          MOVE RP-REAL(1:RP-REALLEN)
                            TO RP-CB(1:RP-REALLEN)
                          MOVE RP-REALLEN TO RP-CBLEN
                          PERFORM RP-CHECK-WRITE-READS
                          IF RP-FAIL = 0
                             ADD 1 TO CV-WRITE-COUNT(RP-V-SLOT)
                             COMPUTE RP-IDX2 = RP-DST-BASE +
                                CV-WRITE-COUNT(RP-V-SLOT)
                             MOVE RP-CB(1:RP-CBLEN)
                               TO CV-WRITE-TEXT(RP-IDX2)
                                 (1:RP-CBLEN)
                             MOVE RP-CBLEN
                               TO CV-WRITE-LEN(RP-IDX2)
                          END-IF
                       END-IF
                    END-IF
                 END-IF
              END-IF
           END-PERFORM
           IF RP-FAIL = 0
              MOVE SN-VTIMEOUT(RP-V-SLOT) TO CV-TIMEOUT(RP-V-SLOT)
              IF CV-TIMEOUT(RP-V-SLOT) < 1 OR
                 CV-TIMEOUT(RP-V-SLOT) > 600
                 MOVE CV-TIMEOUT(RP-V-SLOT) TO RP-FMT-VAL
                 PERFORM RP-FMT-NUM
                 PERFORM RP-ERR-TIMEOUT
              END-IF
           END-IF
           IF RP-FAIL = 0
              MOVE SN-VMAXOUT(RP-V-SLOT) TO CV-MAXOUT(RP-V-SLOT)
              IF CV-MAXOUT(RP-V-SLOT) < 256 OR
                 CV-MAXOUT(RP-V-SLOT) > 262144
                 MOVE CV-MAXOUT(RP-V-SLOT) TO RP-FMT-VAL
                 PERFORM RP-FMT-NUM
                 PERFORM RP-ERR-MAXOUT
              END-IF
           END-IF
           IF RP-FAIL = 0
              MOVE 1 TO CV-PRESENT(RP-V-SLOT)
           END-IF.

       RP-CHECK-WRITE-READS.
           MOVE 0 TO RP-FOUND-COVER
           PERFORM VARYING RP-J FROM 1 BY 1 UNTIL
              RP-J > CV-READ-COUNT(RP-V-SLOT) OR
              RP-FOUND-COVER = 1
              COMPUTE RP-IDX2 = RP-DST-BASE + RP-J
              MOVE SPACES TO RP-CA
              IF CV-READ-LEN(RP-IDX2) > 0
                 MOVE CV-READ-TEXT(RP-IDX2)
                   (1:CV-READ-LEN(RP-IDX2))
                   TO RP-CA(1:CV-READ-LEN(RP-IDX2))
              END-IF
              MOVE CV-READ-LEN(RP-IDX2) TO RP-CALEN
              PERFORM RP-COVERS
              IF RP-COVERED = 1
                 MOVE 1 TO RP-FOUND-COVER
              END-IF
           END-PERFORM
           IF RP-FOUND-COVER = 0
              PERFORM RP-ERR-WRITE-INSIDE
           END-IF.

       RP-COVERS.
           MOVE 0 TO RP-COVERED
           IF RP-CALEN > 0 AND RP-CBLEN > 0
              IF RP-CALEN = RP-CBLEN
                 IF RP-CA(1:RP-CALEN) = RP-CB(1:RP-CBLEN)
                    MOVE 1 TO RP-COVERED
                 END-IF
              ELSE
                 IF RP-CALEN = 1 AND RP-CA(1:1) = "/"
                    IF RP-CB(1:1) = "/"
                       MOVE 1 TO RP-COVERED
                    END-IF
                 ELSE
                    IF RP-CBLEN > RP-CALEN
                       IF RP-CB(1:RP-CALEN) =
                          RP-CA(1:RP-CALEN)
                          IF RP-CB(RP-CALEN + 1:1) = "/"
                             MOVE 1 TO RP-COVERED
                          END-IF
                       END-IF
                    END-IF
                 END-IF
              END-IF
           END-IF.

       RP-CANON-HERE.
           IF RP-HERE-DONE = 0
              CALL "sp_realpath" USING L-HERE L-HERELEN
                RP-REAL RP-REALMAX RP-REALLEN RETURNING RP-RC
              IF RP-RC NOT = 0
                 MOVE RP-RC TO RP-OS-ERRNO
                 PERFORM RP-BUILD-OS
                 MOVE SPACES TO RP-V-RAW
                 IF L-HERELEN > 0
                    MOVE L-HERE(1:L-HERELEN)
                      TO RP-V-RAW(1:L-HERELEN)
                 END-IF
                 MOVE L-HERELEN TO RP-V-RAWLEN
                 PERFORM RP-ERR-HERE-DIR
              ELSE
                 MOVE RP-REAL(1:RP-REALLEN)
                   TO RP-HERE-REAL(1:RP-REALLEN)
                 MOVE RP-REALLEN TO RP-HERE-REALLEN
                 MOVE 1 TO RP-HERE-DONE
              END-IF
           END-IF.

       RP-COVERED-BY-CV-READS.
           MOVE 0 TO RP-COVERED
           COMPUTE RP-BASE = (RP-COV-SLOT - 1) * 32
           PERFORM VARYING RP-J FROM 1 BY 1 UNTIL
              RP-J > CV-READ-COUNT(RP-COV-SLOT) OR
              RP-COVERED = 1
              COMPUTE RP-IDX2 = RP-BASE + RP-J
              MOVE SPACES TO RP-CA
              IF CV-READ-LEN(RP-IDX2) > 0
                 MOVE CV-READ-TEXT(RP-IDX2)
                   (1:CV-READ-LEN(RP-IDX2))
                   TO RP-CA(1:CV-READ-LEN(RP-IDX2))
              END-IF
              MOVE CV-READ-LEN(RP-IDX2) TO RP-CALEN
              PERFORM RP-COVERS
           END-PERFORM.

       RP-COVERED-BY-CV-WRITES.
           MOVE 0 TO RP-COVERED
           COMPUTE RP-BASE = (RP-COV-SLOT - 1) * 32
           PERFORM VARYING RP-J FROM 1 BY 1 UNTIL
              RP-J > CV-WRITE-COUNT(RP-COV-SLOT) OR
              RP-COVERED = 1
              COMPUTE RP-IDX2 = RP-BASE + RP-J
              MOVE SPACES TO RP-CA
              IF CV-WRITE-LEN(RP-IDX2) > 0
                 MOVE CV-WRITE-TEXT(RP-IDX2)
                   (1:CV-WRITE-LEN(RP-IDX2))
                   TO RP-CA(1:CV-WRITE-LEN(RP-IDX2))
              END-IF
              MOVE CV-WRITE-LEN(RP-IDX2) TO RP-CALEN
              PERFORM RP-COVERS
           END-PERFORM.

       RP-INTERSECT-READS.
           MOVE 0 TO RP-EFF-READ-COUNT
           PERFORM VARYING RP-I FROM 1 BY 1 UNTIL
              RP-I > CV-READ-COUNT(2) OR RP-FAIL = 1
              COMPUTE RP-IDX = 32 + RP-I
              MOVE SPACES TO RP-CB
              IF CV-READ-LEN(RP-IDX) > 0
                 MOVE CV-READ-TEXT(RP-IDX)
                   (1:CV-READ-LEN(RP-IDX))
                   TO RP-CB(1:CV-READ-LEN(RP-IDX))
              END-IF
              MOVE CV-READ-LEN(RP-IDX) TO RP-CBLEN
              MOVE 1 TO RP-COV-SLOT
              PERFORM RP-COVERED-BY-CV-READS
              IF RP-COVERED = 1
                 PERFORM RP-ADD-EFF-READ
              END-IF
           END-PERFORM
           PERFORM VARYING RP-I FROM 1 BY 1 UNTIL
              RP-I > CV-READ-COUNT(1) OR RP-FAIL = 1
              MOVE SPACES TO RP-CB
              IF CV-READ-LEN(RP-I) > 0
                 MOVE CV-READ-TEXT(RP-I)
                   (1:CV-READ-LEN(RP-I))
                   TO RP-CB(1:CV-READ-LEN(RP-I))
              END-IF
              MOVE CV-READ-LEN(RP-I) TO RP-CBLEN
              MOVE 2 TO RP-COV-SLOT
              PERFORM RP-COVERED-BY-CV-READS
              IF RP-COVERED = 1
                 PERFORM RP-ADD-EFF-READ
              END-IF
           END-PERFORM.

       RP-ADD-EFF-READ.
           MOVE 0 TO RP-DUPE
           PERFORM VARYING RP-J FROM 1 BY 1 UNTIL
              RP-J > RP-EFF-READ-COUNT OR RP-DUPE = 1
              IF RP-EFF-READ-LEN(RP-J) = RP-CBLEN
                 IF RP-CBLEN = 0
                    MOVE 1 TO RP-DUPE
                 ELSE
                    IF RP-EFF-READ-TEXT(RP-J)
                       (1:RP-CBLEN) =
                       RP-CB(1:RP-CBLEN)
                       MOVE 1 TO RP-DUPE
                    END-IF
                 END-IF
              END-IF
           END-PERFORM
           IF RP-DUPE = 0
              ADD 1 TO RP-EFF-READ-COUNT
              IF RP-EFF-READ-COUNT <= 64
                 MOVE RP-CBLEN
                   TO RP-EFF-READ-LEN(RP-EFF-READ-COUNT)
                 IF RP-CBLEN > 0
                    MOVE RP-CB(1:RP-CBLEN)
                      TO RP-EFF-READ-TEXT(RP-EFF-READ-COUNT)
                        (1:RP-CBLEN)
                 END-IF
              END-IF
           END-IF.

       RP-INTERSECT-WRITES.
           MOVE 0 TO RP-EFF-WRITE-COUNT
           PERFORM VARYING RP-I FROM 1 BY 1 UNTIL
              RP-I > CV-WRITE-COUNT(2) OR RP-FAIL = 1
              COMPUTE RP-IDX = 32 + RP-I
              MOVE SPACES TO RP-CB
              IF CV-WRITE-LEN(RP-IDX) > 0
                 MOVE CV-WRITE-TEXT(RP-IDX)
                   (1:CV-WRITE-LEN(RP-IDX))
                   TO RP-CB(1:CV-WRITE-LEN(RP-IDX))
              END-IF
              MOVE CV-WRITE-LEN(RP-IDX) TO RP-CBLEN
              MOVE 1 TO RP-COV-SLOT
              PERFORM RP-COVERED-BY-CV-WRITES
              IF RP-COVERED = 1
                 PERFORM RP-ADD-EFF-WRITE
              END-IF
           END-PERFORM
           PERFORM VARYING RP-I FROM 1 BY 1 UNTIL
              RP-I > CV-WRITE-COUNT(1) OR RP-FAIL = 1
              MOVE SPACES TO RP-CB
              IF CV-WRITE-LEN(RP-I) > 0
                 MOVE CV-WRITE-TEXT(RP-I)
                   (1:CV-WRITE-LEN(RP-I))
                   TO RP-CB(1:CV-WRITE-LEN(RP-I))
              END-IF
              MOVE CV-WRITE-LEN(RP-I) TO RP-CBLEN
              MOVE 2 TO RP-COV-SLOT
              PERFORM RP-COVERED-BY-CV-WRITES
              IF RP-COVERED = 1
                 PERFORM RP-ADD-EFF-WRITE
              END-IF
           END-PERFORM.

       RP-ADD-EFF-WRITE.
           MOVE 0 TO RP-DUPE
           PERFORM VARYING RP-J FROM 1 BY 1 UNTIL
              RP-J > RP-EFF-WRITE-COUNT OR RP-DUPE = 1
              IF RP-EFF-WRITE-LEN(RP-J) = RP-CBLEN
                 IF RP-CBLEN = 0
                    MOVE 1 TO RP-DUPE
                 ELSE
                    IF RP-EFF-WRITE-TEXT(RP-J)
                       (1:RP-CBLEN) =
                       RP-CB(1:RP-CBLEN)
                       MOVE 1 TO RP-DUPE
                    END-IF
                 END-IF
              END-IF
           END-PERFORM
           IF RP-DUPE = 0
              ADD 1 TO RP-EFF-WRITE-COUNT
              IF RP-EFF-WRITE-COUNT <= 64
                 MOVE RP-CBLEN
                   TO RP-EFF-WRITE-LEN(RP-EFF-WRITE-COUNT)
                 IF RP-CBLEN > 0
                    MOVE RP-CB(1:RP-CBLEN)
                      TO RP-EFF-WRITE-TEXT(RP-EFF-WRITE-COUNT)
                        (1:RP-CBLEN)
                 END-IF
              END-IF
           END-IF.

       RP-COPY-EFF-READS-1.
           MOVE 0 TO RP-EFF-READ-COUNT
           PERFORM VARYING RP-I FROM 1 BY 1 UNTIL
              RP-I > CV-READ-COUNT(1)
              ADD 1 TO RP-EFF-READ-COUNT
              IF RP-EFF-READ-COUNT <= 64
                 MOVE CV-READ-LEN(RP-I)
                   TO RP-EFF-READ-LEN(RP-EFF-READ-COUNT)
                 IF CV-READ-LEN(RP-I) > 0
                    MOVE CV-READ-TEXT(RP-I)
                      (1:CV-READ-LEN(RP-I))
                      TO RP-EFF-READ-TEXT(RP-EFF-READ-COUNT)
                        (1:CV-READ-LEN(RP-I))
                 END-IF
              END-IF
           END-PERFORM.

       RP-COPY-EFF-WRITES-1.
           MOVE 0 TO RP-EFF-WRITE-COUNT
           PERFORM VARYING RP-I FROM 1 BY 1 UNTIL
              RP-I > CV-WRITE-COUNT(1)
              ADD 1 TO RP-EFF-WRITE-COUNT
              IF RP-EFF-WRITE-COUNT <= 64
                 MOVE CV-WRITE-LEN(RP-I)
                   TO RP-EFF-WRITE-LEN(RP-EFF-WRITE-COUNT)
                 IF CV-WRITE-LEN(RP-I) > 0
                    MOVE CV-WRITE-TEXT(RP-I)
                      (1:CV-WRITE-LEN(RP-I))
                      TO RP-EFF-WRITE-TEXT(RP-EFF-WRITE-COUNT)
                        (1:CV-WRITE-LEN(RP-I))
                 END-IF
              END-IF
           END-PERFORM.

       RP-EMIT-VIEW.
           IF RP-EFF-VIEW-PRESENT = 0
              IF L-VIEW-MAX < 4
                 PERFORM RP-ERR-VIEW-LIMIT
              ELSE
                 MOVE "null" TO L-VIEW-OUT(1:4)
                 MOVE 4 TO L-VIEW-LEN
              END-IF
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO RP-VOUTLEN
           MOVE 0 TO RP-FAIL
           MOVE '{"read":[' TO RP-LIT
           PERFORM RP-VOUT-LIT
           PERFORM VARYING RP-I FROM 1 BY 1 UNTIL
              RP-I > RP-EFF-READ-COUNT OR RP-FAIL = 1
              IF RP-I > 1
                 MOVE "," TO RP-LIT
                 PERFORM RP-VOUT-LIT
              END-IF
              MOVE SPACES TO RP-STR
              IF RP-EFF-READ-LEN(RP-I) > 0
                 MOVE RP-EFF-READ-TEXT(RP-I)
                   (1:RP-EFF-READ-LEN(RP-I))
                   TO RP-STR(1:RP-EFF-READ-LEN(RP-I))
              END-IF
              MOVE RP-EFF-READ-LEN(RP-I) TO RP-STRLEN
              PERFORM RP-VOUT-STR
           END-PERFORM
           MOVE '],"write":[' TO RP-LIT
           PERFORM RP-VOUT-LIT
           PERFORM VARYING RP-I FROM 1 BY 1 UNTIL
              RP-I > RP-EFF-WRITE-COUNT OR RP-FAIL = 1
              IF RP-I > 1
                 MOVE "," TO RP-LIT
                 PERFORM RP-VOUT-LIT
              END-IF
              MOVE SPACES TO RP-STR
              IF RP-EFF-WRITE-LEN(RP-I) > 0
                 MOVE RP-EFF-WRITE-TEXT(RP-I)
                   (1:RP-EFF-WRITE-LEN(RP-I))
                   TO RP-STR(1:RP-EFF-WRITE-LEN(RP-I))
              END-IF
              MOVE RP-EFF-WRITE-LEN(RP-I) TO RP-STRLEN
              PERFORM RP-VOUT-STR
           END-PERFORM
           MOVE '],"timeout_seconds":' TO RP-LIT
           PERFORM RP-VOUT-LIT
           MOVE RP-EFF-TIMEOUT TO RP-FMT-VAL
           PERFORM RP-FMT-NUM
           MOVE SPACES TO RP-STR
           MOVE RP-FMT-OUT(1:RP-FMT-LEN)
             TO RP-STR(1:RP-FMT-LEN)
           MOVE RP-FMT-LEN TO RP-STRLEN
           PERFORM RP-VOUT-RAW
           MOVE ',"max_output_bytes":' TO RP-LIT
           PERFORM RP-VOUT-LIT
           MOVE RP-EFF-MAXOUT TO RP-FMT-VAL
           PERFORM RP-FMT-NUM
           MOVE SPACES TO RP-STR
           MOVE RP-FMT-OUT(1:RP-FMT-LEN)
             TO RP-STR(1:RP-FMT-LEN)
           MOVE RP-FMT-LEN TO RP-STRLEN
           PERFORM RP-VOUT-RAW
           MOVE '}' TO RP-LIT
           PERFORM RP-VOUT-LIT
           IF RP-FAIL = 0
              IF RP-VOUTLEN > L-VIEW-MAX
                 PERFORM RP-ERR-VIEW-LIMIT
              ELSE
                 IF RP-VOUTLEN > 0
                    MOVE RP-VOUT(1:RP-VOUTLEN)
                      TO L-VIEW-OUT(1:RP-VOUTLEN)
                 END-IF
                 MOVE RP-VOUTLEN TO L-VIEW-LEN
              END-IF
           END-IF.

       RP-VOUT-LIT.
           MOVE 0 TO RP-LITLEN
           PERFORM VARYING RP-LITI FROM 512 BY -1 UNTIL
              RP-LITI < 1 OR RP-LIT(RP-LITI:1) NOT = SPACE
              CONTINUE
           END-PERFORM
           MOVE RP-LITI TO RP-LITLEN
           IF RP-LITLEN > 0
              IF RP-VOUTLEN + RP-LITLEN > RP-OUT-CAP
                 PERFORM RP-ERR-VIEW-LIMIT
              ELSE
                 MOVE RP-LIT(1:RP-LITLEN)
                   TO RP-VOUT(RP-VOUTLEN + 1:RP-LITLEN)
                 ADD RP-LITLEN TO RP-VOUTLEN
              END-IF
           END-IF.

       RP-VOUT-RAW.
           IF RP-STRLEN > 0
              IF RP-VOUTLEN + RP-STRLEN > RP-OUT-CAP
                 PERFORM RP-ERR-VIEW-LIMIT
              ELSE
                 MOVE RP-STR(1:RP-STRLEN)
                   TO RP-VOUT(RP-VOUTLEN + 1:RP-STRLEN)
                 ADD RP-STRLEN TO RP-VOUTLEN
              END-IF
           END-IF.

       RP-VOUT-STR.
           CALL "JSON-ESCAPE" USING RP-STR RP-STRLEN RP-ESC
             RP-OUT-CAP RP-ESCLEN RP-JERR
           IF RP-JERR NOT = SPACES
              PERFORM RP-ERR-VIEW-LIMIT
           ELSE
              IF RP-VOUTLEN + RP-ESCLEN + 2 > RP-OUT-CAP
                 PERFORM RP-ERR-VIEW-LIMIT
              ELSE
                 MOVE '"' TO RP-VOUT(RP-VOUTLEN + 1:1)
                 ADD 1 TO RP-VOUTLEN
                 IF RP-ESCLEN > 0
                    MOVE RP-ESC(1:RP-ESCLEN)
                      TO RP-VOUT(RP-VOUTLEN + 1:RP-ESCLEN)
                    ADD RP-ESCLEN TO RP-VOUTLEN
                 END-IF
                 MOVE '"' TO RP-VOUT(RP-VOUTLEN + 1:1)
                 ADD 1 TO RP-VOUTLEN
              END-IF
           END-IF.

       RP-EFFECTIVE-SYSTEM.
           IF L-SYSTEM-PRESENT NOT = 0
              IF L-SYSTEMLEN > L-SYSTEM-MAX
                 PERFORM RP-ERR-SYSTEM-LIMIT
              ELSE
                 IF L-SYSTEMLEN > 0
                    MOVE L-SYSTEM(1:L-SYSTEMLEN)
                      TO L-SYSTEM-OUT(1:L-SYSTEMLEN)
                 END-IF
                 MOVE L-SYSTEMLEN TO L-SYSTEM-LEN
                 MOVE 1 TO L-SYSTEM-OUT-PRESENT
              END-IF
           ELSE
              IF SN-SYS-PRESENT(1) = 1 AND SN-SYS-LEN(1) > 0
                 IF SN-SYS-LEN(1) > L-SYSTEM-MAX
                    PERFORM RP-ERR-SYSTEM-LIMIT
                 ELSE
                    MOVE SN-SYS-TEXT(1)(1:SN-SYS-LEN(1))
                      TO L-SYSTEM-OUT(1:SN-SYS-LEN(1))
                    MOVE SN-SYS-LEN(1) TO L-SYSTEM-LEN
                    MOVE 1 TO L-SYSTEM-OUT-PRESENT
                 END-IF
              ELSE
                 MOVE 0 TO L-SYSTEM-LEN L-SYSTEM-OUT-PRESENT
              END-IF
           END-IF.

       RP-EFFECTIVE-LIMITS.
           MOVE L-JOB-REQUESTS TO RP-LIM-REQ-EFF
           IF SN-LIM-REQ(1) < RP-LIM-REQ-EFF
              MOVE SN-LIM-REQ(1) TO RP-LIM-REQ-EFF
           END-IF
           IF SN-LIM-REQ(2) < RP-LIM-REQ-EFF
              MOVE SN-LIM-REQ(2) TO RP-LIM-REQ-EFF
           END-IF
           MOVE SN-LIM-TOOL(1) TO RP-LIM-TOOL-EFF
           IF SN-LIM-TOOL(2) < RP-LIM-TOOL-EFF
              MOVE SN-LIM-TOOL(2) TO RP-LIM-TOOL-EFF
           END-IF
           IF L-JOB-TOOLCALLS-PRESENT NOT = 0
              IF L-JOB-TOOLCALLS < RP-LIM-TOOL-EFF
                 MOVE L-JOB-TOOLCALLS TO RP-LIM-TOOL-EFF
              END-IF
           END-IF
           MOVE L-JOB-SECONDS TO RP-LIM-WALL-EFF
           IF SN-LIM-WALL(1) < RP-LIM-WALL-EFF
              MOVE SN-LIM-WALL(1) TO RP-LIM-WALL-EFF
           END-IF
           IF SN-LIM-WALL(2) < RP-LIM-WALL-EFF
              MOVE SN-LIM-WALL(2) TO RP-LIM-WALL-EFF
           END-IF
           MOVE RP-LIM-REQ-EFF TO L-REQUESTS-OUT
           MOVE RP-LIM-TOOL-EFF TO L-TOOLCALLS-OUT
           MOVE RP-LIM-WALL-EFF TO L-WALL-OUT.

       RP-FMT-NUM.
           MOVE RP-FMT-VAL TO RP-FMT-D
           MOVE RP-FMT-D TO RP-FMT-X
           MOVE SPACES TO RP-FMT-OUT
           MOVE 0 TO RP-FMT-LEN
           PERFORM VARYING RP-FMTI FROM 1 BY 1 UNTIL RP-FMTI > 18
              IF RP-FMT-LEN = 0
                 IF RP-FMT-X(RP-FMTI:1) NOT = SPACE
                    ADD 1 TO RP-FMT-LEN
                    MOVE RP-FMT-X(RP-FMTI:1)
                      TO RP-FMT-OUT(RP-FMT-LEN:1)
                 END-IF
              ELSE
                 ADD 1 TO RP-FMT-LEN
                 MOVE RP-FMT-X(RP-FMTI:1)
                   TO RP-FMT-OUT(RP-FMT-LEN:1)
              END-IF
           END-PERFORM
           IF RP-FMT-LEN = 0
              MOVE "0" TO RP-FMT-OUT(1:1)
              MOVE 1 TO RP-FMT-LEN
           END-IF.

       RP-BUILD-OS.
           MOVE SPACES TO RP-OS-TEXT
           EVALUATE RP-OS-ERRNO
              WHEN 2
                 MOVE "No such file or directory (os error 2)"
                   TO RP-OS-TEXT
              WHEN 13
                 MOVE "Permission denied (os error 13)"
                   TO RP-OS-TEXT
              WHEN 20
                 MOVE "Not a directory (os error 20)"
                   TO RP-OS-TEXT
              WHEN OTHER
                 MOVE RP-OS-ERRNO TO RP-FMT-VAL
                 PERFORM RP-FMT-NUM
                 MOVE SPACES TO RP-OS-TEXT
                 STRING
                   "I/O error (os error " DELIMITED BY SIZE
                   RP-FMT-OUT(1:RP-FMT-LEN) DELIMITED BY SIZE
                   ")" DELIMITED BY SIZE
                   INTO RP-OS-TEXT
                 END-STRING
           END-EVALUATE
           MOVE 0 TO RP-OS-TEXTLEN
           PERFORM VARYING RP-OSI FROM 128 BY -1 UNTIL
              RP-OSI < 1 OR RP-OS-TEXT(RP-OSI:1) NOT = SPACE
              CONTINUE
           END-PERFORM
           MOVE RP-OSI TO RP-OS-TEXTLEN.

      * Error construction helpers.
       RP-E-RESET.
           MOVE SPACES TO RP-ERRBUF
           MOVE 0 TO RP-ERRLEN.

       RP-E-LIT.
           MOVE 0 TO RP-LITLEN
           PERFORM VARYING RP-LITI FROM 512 BY -1 UNTIL
              RP-LITI < 1 OR RP-LIT(RP-LITI:1) NOT = SPACE
              CONTINUE
           END-PERFORM
           MOVE RP-LITI TO RP-LITLEN
           IF RP-LITLEN > 0
              IF RP-ERRLEN + RP-LITLEN <= 512
                 MOVE RP-LIT(1:RP-LITLEN)
                   TO RP-ERRBUF(RP-ERRLEN + 1:RP-LITLEN)
                 ADD RP-LITLEN TO RP-ERRLEN
              END-IF
           END-IF.

       RP-E-VAR.
           IF RP-VAR-LEN > 0
              IF RP-ERRLEN + RP-VAR-LEN <= 512
                 MOVE RP-VAR-STR(1:RP-VAR-LEN)
                   TO RP-ERRBUF(RP-ERRLEN + 1:RP-VAR-LEN)
                 ADD RP-VAR-LEN TO RP-ERRLEN
              END-IF
           END-IF.

       RP-E-OS.
           IF RP-OS-TEXTLEN > 0
              IF RP-ERRLEN + RP-OS-TEXTLEN <= 512
                 MOVE RP-OS-TEXT(1:RP-OS-TEXTLEN)
                   TO RP-ERRBUF(RP-ERRLEN + 1:RP-OS-TEXTLEN)
                 ADD RP-OS-TEXTLEN TO RP-ERRLEN
              END-IF
           END-IF.

       RP-E-SPACE.
           IF RP-ERRLEN < 512
              MOVE " " TO RP-ERRBUF(RP-ERRLEN + 1:1)
              ADD 1 TO RP-ERRLEN
           END-IF.

       RP-E-FINISH.
           MOVE SPACES TO RP-ERR
           IF RP-ERRLEN > 0
              MOVE RP-ERRBUF(1:RP-ERRLEN)
                TO RP-ERR(1:RP-ERRLEN)
           END-IF
           MOVE 1 TO RP-FAIL.

       RP-SET-VAR-ROLE.
           MOVE SPACES TO RP-VAR-STR
           MOVE RP-ROLE-NAMELEN TO RP-VAR-LEN
           IF RP-ROLE-NAMELEN > 0
              MOVE RP-ROLE-NAME(1:RP-ROLE-NAMELEN)
                TO RP-VAR-STR(1:RP-ROLE-NAMELEN)
           END-IF.

       RP-SET-VAR-LEAD.
           MOVE SPACES TO RP-VAR-STR
           MOVE RP-LEAD-NAMELEN TO RP-VAR-LEN
           IF RP-LEAD-NAMELEN > 0
              MOVE RP-LEAD-NAME(1:RP-LEAD-NAMELEN)
                TO RP-VAR-STR(1:RP-LEAD-NAMELEN)
           END-IF.

       RP-SET-VAR-ROUTE.
           MOVE SPACES TO RP-VAR-STR
           MOVE RP-ROUTE-NAMELEN TO RP-VAR-LEN
           IF RP-ROUTE-NAMELEN > 0
              MOVE RP-ROUTE-NAME(1:RP-ROUTE-NAMELEN)
                TO RP-VAR-STR(1:RP-ROUTE-NAMELEN)
           END-IF.

       RP-SET-VAR-RAW.
           MOVE SPACES TO RP-VAR-STR
           MOVE RP-V-RAWLEN TO RP-VAR-LEN
           IF RP-V-RAWLEN > 0
              MOVE RP-V-RAW(1:RP-V-RAWLEN)
                TO RP-VAR-STR(1:RP-V-RAWLEN)
           END-IF.

       RP-ERR-ROLE-SELECTION.
           PERFORM RP-E-RESET
           MOVE "role_selection_disabled: automatic specialist r"
             TO RP-LIT
           PERFORM RP-E-LIT
           MOVE "ole selection is disabled for this role"
             TO RP-LIT
           PERFORM RP-E-LIT
           PERFORM RP-E-FINISH.

       RP-ERR-ROLE-NOT-ALLOWED.
           PERFORM RP-E-RESET
           MOVE "role_not_allowed: role """ TO RP-LIT
           PERFORM RP-E-LIT
           PERFORM RP-SET-VAR-ROLE
           PERFORM RP-E-VAR
           MOVE """ is not allowed for delegation by role """
             TO RP-LIT
           PERFORM RP-E-LIT
           PERFORM RP-SET-VAR-LEAD
           PERFORM RP-E-VAR
           MOVE """" TO RP-LIT
           PERFORM RP-E-LIT
           PERFORM RP-E-FINISH.

       RP-ERR-PROJECT-OPTIN.
           PERFORM RP-E-RESET
           MOVE "project_role_not_opted_in: project role """ TO RP-LIT
           PERFORM RP-E-LIT
           PERFORM RP-SET-VAR-ROLE
           PERFORM RP-E-VAR
           MOVE """ requires explicit user opt-in in allow_proje"
             TO RP-LIT
           PERFORM RP-E-LIT
           MOVE "ct_roles" TO RP-LIT
           PERFORM RP-E-LIT
           PERFORM RP-E-FINISH.

       RP-ERR-ROUTE-ROLE.
           PERFORM RP-E-RESET
           MOVE "route """ TO RP-LIT
           PERFORM RP-E-LIT
           PERFORM RP-SET-VAR-ROUTE
           PERFORM RP-E-VAR
           MOVE """ is not authorized by role """ TO RP-LIT
           PERFORM RP-E-LIT
           PERFORM RP-SET-VAR-ROLE
           PERFORM RP-E-VAR
           MOVE """" TO RP-LIT
           PERFORM RP-E-LIT
           PERFORM RP-E-FINISH.

       RP-ERR-ROUTE-LEAD.
           PERFORM RP-E-RESET
           MOVE "route """ TO RP-LIT
           PERFORM RP-E-LIT
           PERFORM RP-SET-VAR-ROUTE
           PERFORM RP-E-VAR
           MOVE """ is not authorized by lead role """ TO RP-LIT
           PERFORM RP-E-LIT
           PERFORM RP-SET-VAR-LEAD
           PERFORM RP-E-VAR
           MOVE """" TO RP-LIT
           PERFORM RP-E-LIT
           PERFORM RP-E-FINISH.

       RP-ERR-ROUTE-SUBAGENTS.
           PERFORM RP-E-RESET
           MOVE "route """ TO RP-LIT
           PERFORM RP-E-LIT
           PERFORM RP-SET-VAR-ROUTE
           PERFORM RP-E-VAR
           MOVE """ is not authorized for subagents by lead role """
             TO RP-LIT
           PERFORM RP-E-LIT
           PERFORM RP-SET-VAR-LEAD
           PERFORM RP-E-VAR
           MOVE """" TO RP-LIT
           PERFORM RP-E-LIT
           PERFORM RP-E-FINISH.

       RP-ERR-READ-ABS.
           PERFORM RP-E-RESET
           MOVE "view.read must contain at least one absolute pa"
             TO RP-LIT
           PERFORM RP-E-LIT
           MOVE "th" TO RP-LIT
           PERFORM RP-E-LIT
           PERFORM RP-E-FINISH.

       RP-ERR-WRITE-INSIDE.
           PERFORM RP-E-RESET
           MOVE "view.write contains """ TO RP-LIT
           PERFORM RP-E-LIT
           PERFORM RP-SET-VAR-RAW
           PERFORM RP-E-VAR
           MOVE """, which is not inside a directory listed in"
             TO RP-LIT
           PERFORM RP-E-LIT
           MOVE " view.read" TO RP-LIT
           PERFORM RP-E-LIT
           PERFORM RP-E-FINISH.

       RP-ERR-TIMEOUT.
           PERFORM RP-E-RESET
           MOVE "view.timeout_seconds out of bounds (1..=600):"
             TO RP-LIT
           PERFORM RP-E-LIT
           PERFORM RP-E-SPACE
           MOVE SPACES TO RP-VAR-STR
           MOVE RP-FMT-OUT(1:RP-FMT-LEN)
             TO RP-VAR-STR(1:RP-FMT-LEN)
           MOVE RP-FMT-LEN TO RP-VAR-LEN
           PERFORM RP-E-VAR
           PERFORM RP-E-FINISH.

       RP-ERR-MAXOUT.
           PERFORM RP-E-RESET
           MOVE "view.max_output_bytes out of bounds (256..=2621"
             TO RP-LIT
           PERFORM RP-E-LIT
           MOVE "44):" TO RP-LIT
           PERFORM RP-E-LIT
           PERFORM RP-E-SPACE
           MOVE SPACES TO RP-VAR-STR
           MOVE RP-FMT-OUT(1:RP-FMT-LEN)
             TO RP-VAR-STR(1:RP-FMT-LEN)
           MOVE RP-FMT-LEN TO RP-VAR-LEN
           PERFORM RP-E-VAR
           PERFORM RP-E-FINISH.

       RP-ERR-VIEW-DIR.
           PERFORM RP-E-RESET
           MOVE "view directory """ TO RP-LIT
           PERFORM RP-E-LIT
           PERFORM RP-SET-VAR-RAW
           PERFORM RP-E-VAR
           MOVE '":' TO RP-LIT
           PERFORM RP-E-LIT
           PERFORM RP-E-SPACE
           PERFORM RP-E-OS
           PERFORM RP-E-FINISH.

       RP-ERR-VIEW-NOTDIR.
           PERFORM RP-E-RESET
           MOVE "view directory """ TO RP-LIT
           PERFORM RP-E-LIT
           PERFORM RP-SET-VAR-RAW
           PERFORM RP-E-VAR
           MOVE """ is not a directory" TO RP-LIT
           PERFORM RP-E-LIT
           PERFORM RP-E-FINISH.

       RP-ERR-HERE-DIR.
           PERFORM RP-E-RESET
           MOVE "directory """ TO RP-LIT
           PERFORM RP-E-LIT
           PERFORM RP-SET-VAR-RAW
           PERFORM RP-E-VAR
           MOVE '":' TO RP-LIT
           PERFORM RP-E-LIT
           PERFORM RP-E-SPACE
           PERFORM RP-E-OS
           PERFORM RP-E-FINISH.

       RP-ERR-CHANGES-WRITE.
           PERFORM RP-E-RESET
           MOVE "view.write is empty: changes require at least one"
             TO RP-LIT
           PERFORM RP-E-LIT
           MOVE " writable directory" TO RP-LIT
           PERFORM RP-E-LIT
           PERFORM RP-E-FINISH.

       RP-ERR-NO-READ.
           PERFORM RP-E-RESET
           MOVE "specialist role shares no readable directories wi"
             TO RP-LIT
           PERFORM RP-E-LIT
           MOVE "th the lead" TO RP-LIT
           PERFORM RP-E-LIT
           PERFORM RP-E-FINISH.

       RP-ERR-NO-WRITE.
           PERFORM RP-E-RESET
           MOVE "specialist role shares no writable directories wi"
             TO RP-LIT
           PERFORM RP-E-LIT
           MOVE "th the lead" TO RP-LIT
           PERFORM RP-E-LIT
           PERFORM RP-E-FINISH.

       RP-ERR-SYSTEM-LIMIT.
           PERFORM RP-E-RESET
           MOVE "resource_limit: system prompt too large" TO RP-LIT
           PERFORM RP-E-LIT
           PERFORM RP-E-FINISH.

       RP-ERR-VIEW-LIMIT.
           PERFORM RP-E-RESET
           MOVE "resource_limit: canonical view JSON too large"
             TO RP-LIT
           PERFORM RP-E-LIT
           PERFORM RP-E-FINISH.
