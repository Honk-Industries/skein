       IDENTIFICATION DIVISION.
       PROGRAM-ID. JOURNAL-WRITE.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 JW-DIR PIC X(4096).
       01 JW-DIRLEN PIC S9(9) COMP-5.
       01 JW-PATH PIC X(4096).
       01 JW-PATHLEN PIC S9(9) COMP-5.
       01 JW-LOCKPATH PIC X(4096).
       01 JW-LOCKPATHLEN PIC S9(9) COMP-5.
       01 JW-BLOBPATH PIC X(4096).
       01 JW-BLOBPATHLEN PIC S9(9) COMP-5.
       01 JW-BLOBDIR PIC X(4096).
       01 JW-BLOBDIRLEN PIC S9(9) COMP-5.
       01 JW-PAYLOAD PIC X(4194304).
       01 JW-PAYLOADLEN PIC S9(9) COMP-5.
       01 JW-STAMPED PIC X(4194304).
       01 JW-STAMPEDLEN PIC S9(9) COMP-5.
       01 JW-FRAMEPAY PIC X(4194304).
       01 JW-FRAMEPAYLEN PIC S9(9) COMP-5.
       01 JW-FRAME PIC X(4194304).
       01 JW-FRAMELEN PIC S9(9) COMP-5.
       01 JW-PREFIX PIC X(256).
       01 JW-PREFIXLEN PIC S9(9) COMP-5.
       01 JW-REF PIC X(256).
       01 JW-REFLEN PIC S9(9) COMP-5.
       01 JW-SHA PIC X(64).
       01 JW-PREV PIC X(64).
       01 JW-GENESIS PIC X(64) VALUE ALL "0".
       01 JW-SEQ PIC 9(18).
       01 JW-PLEN PIC 9(18).
       01 JW-STAMPEDLEN-D PIC 9(18).
       01 JW-MS PIC S9(18) COMP-5.
       01 JW-FMT-D PIC Z(17)9.
       01 JW-FMT-X PIC X(18).
       01 JW-N PIC S9(9) COMP-5.
       01 JW-FD PIC S9(9) COMP-5.
       01 JW-ERR PIC S9(9) COMP-5.
       01 JW-RC PIC S9(9) COMP-5.
       01 JW-FAIL PIC S9(4) COMP-5.
       01 JW-ERRMSG PIC X(512).
       01 JW-EXISTS PIC S9(9) COMP-5.
       01 JW-PATHLEN2 PIC S9(9) COMP-5.
       01 JW-MODE PIC S9(9) COMP-5 VALUE 384.
       01 JW-DIRMODE PIC S9(9) COMP-5 VALUE 448.
       01 JW-NODE PIC S9(9) COMP-5.
       01 JW-JERR PIC X(32).
       01 JW-JERRPOS PIC S9(9) COMP-5.
       01 JW-TYPE PIC S9(9) COMP-5.
       01 JW-COUNT PIC S9(9) COMP-5.
       01 JW-TAILCODE PIC S9(4) COMP-5.
       01 JW-TAILOFF PIC S9(18) COMP-5.
       01 JW-TAILDET PIC X(512).
       01 JW-READERR PIC X(512).
       01 JW-I PIC S9(9) COMP-5.
       01 JW-EMPTY PIC X VALUE SPACE.
       LINKAGE SECTION.
       01 L-DIR PIC X(4096).
       01 L-DIRLEN PIC S9(9) COMP-5.
       01 L-PAYLOAD PIC X(4194304).
       01 L-PAYLOADLEN PIC S9(9) COMP-5.
       01 L-SHA PIC X(64).
       01 L-ERR PIC X(512).
       PROCEDURE DIVISION.
       ENTRY "JOURNAL-APPEND" USING L-DIR L-DIRLEN L-PAYLOAD
             L-PAYLOADLEN L-SHA L-ERR.
           MOVE SPACES TO L-SHA L-ERR JW-ERRMSG
           MOVE 0 TO JW-FAIL
           MOVE -1 TO JW-FD
           MOVE L-DIR(1:L-DIRLEN) TO JW-DIR(1:L-DIRLEN)
           MOVE L-DIRLEN TO JW-DIRLEN
           MOVE L-PAYLOAD(1:L-PAYLOADLEN)
             TO JW-PAYLOAD(1:L-PAYLOADLEN)
           MOVE L-PAYLOADLEN TO JW-PAYLOADLEN
           PERFORM JW-BUILD-PATHS
           IF JW-FAIL = 1
              MOVE JW-ERRMSG TO L-ERR
              GOBACK
           END-IF
      * Lock the thread writer lock.
           CALL "sp_flock_exclusive" USING JW-LOCKPATH
             JW-LOCKPATHLEN JW-FD JW-ERR RETURNING JW-RC
      * -2 means the run lock already covers this path in this process.
           IF JW-FD = -2
              CONTINUE
           ELSE
              IF JW-FD < 0
                 IF JW-ERR = 35
                    STRING "writer_locked: another process is using"
                      " this thread" DELIMITED BY SIZE
                      INTO JW-ERRMSG
                    END-STRING
                 ELSE
                    MOVE JW-ERR TO JW-N
                    PERFORM JW-FMT
                    MOVE SPACES TO JW-ERRMSG
                    STRING "flock error: "
                      FUNCTION TRIM(JW-FMT-X)
                      DELIMITED BY SIZE INTO JW-ERRMSG
                    END-STRING
                 END-IF
                 MOVE 1 TO JW-FAIL
                 MOVE JW-ERRMSG TO L-ERR
                 GOBACK
              END-IF
           END-IF
      * Read the existing journal to get the chain head.
           CALL "sp_file_exists" USING JW-PATH JW-PATHLEN JW-EXISTS
             RETURNING JW-RC
           MOVE JW-GENESIS TO JW-PREV
           MOVE 0 TO JW-SEQ JW-COUNT
           IF JW-EXISTS = 1
              CALL "JOURNAL-READ" USING JW-DIR JW-DIRLEN JW-READERR
                JW-TAILCODE JW-TAILOFF JW-TAILDET
              IF JW-READERR NOT = SPACES
                 MOVE JW-READERR TO JW-ERRMSG
                 MOVE 1 TO JW-FAIL
              ELSE
                 IF JW-TAILCODE NOT = 0
                    MOVE "the last record is incomplete or corrupt"
                      TO JW-ERRMSG
                    MOVE 1 TO JW-FAIL
                 ELSE
                    CALL "JOURNAL-RECORD-COUNT" USING JW-COUNT
                    CALL "JOURNAL-LAST-SHA" USING JW-PREV
                 END-IF
              END-IF
           END-IF
           IF JW-FAIL = 1
              PERFORM JW-UNLOCK
              MOVE JW-ERRMSG TO L-ERR
              GOBACK
           END-IF
      * Validate the caller's record JSON is an object.
           CALL "JSON-PARSE" USING JW-PAYLOAD JW-PAYLOADLEN JW-NODE
             JW-JERR JW-JERRPOS
           IF JW-NODE = 0
              MOVE "invalid record JSON" TO JW-ERRMSG
              MOVE 1 TO JW-FAIL
           ELSE
              CALL "JSON-TYPE" USING JW-NODE JW-TYPE
              IF JW-TYPE NOT = 1
                 MOVE "record is not a JSON object" TO JW-ERRMSG
                 MOVE 1 TO JW-FAIL
              END-IF
           END-IF
           IF JW-FAIL = 1
              PERFORM JW-UNLOCK
              MOVE JW-ERRMSG TO L-ERR
              GOBACK
           END-IF
      * Prefix the record with its wall-clock timestamp.
           CALL "sp_wall_ms" USING JW-MS RETURNING JW-RC
           MOVE JW-MS TO JW-FMT-D
           MOVE JW-FMT-D TO JW-FMT-X
           MOVE FUNCTION TRIM(JW-FMT-X) TO JW-FMT-X
           MOVE SPACES TO JW-STAMPED
           MOVE '{"at":' TO JW-STAMPED(1:6)
           MOVE 6 TO JW-STAMPEDLEN
           MOVE 0 TO JW-N
           PERFORM VARYING JW-I FROM 1 BY 1 UNTIL JW-I > 18
              IF JW-FMT-X(JW-I:1) = SPACE
                 EXIT PERFORM
              END-IF
              ADD 1 TO JW-N
           END-PERFORM
           MOVE JW-FMT-X(1:JW-N) TO JW-STAMPED(7:JW-N)
           ADD JW-N TO JW-STAMPEDLEN
           MOVE "," TO JW-STAMPED(JW-STAMPEDLEN + 1:1)
           ADD 1 TO JW-STAMPEDLEN
           IF JW-PAYLOADLEN > 1
              COMPUTE JW-N = JW-PAYLOADLEN - 1
              MOVE JW-PAYLOAD(2:JW-N)
                TO JW-STAMPED(JW-STAMPEDLEN + 1:JW-N)
              ADD JW-N TO JW-STAMPEDLEN
           END-IF
      * Store large records as content-addressed blobs.
           MOVE 0 TO JW-N
           CALL "sp_sha256" USING JW-EMPTY JW-N JW-STAMPED
             JW-STAMPEDLEN JW-SHA
           IF JW-STAMPEDLEN >= 32768
              CALL "sp_mkdir" USING JW-BLOBDIR JW-BLOBDIRLEN JW-DIRMODE
                RETURNING JW-RC
              IF JW-RC NOT = 0 AND JW-RC NOT = 17
                 MOVE "cannot create blobs directory" TO JW-ERRMSG
                 MOVE 1 TO JW-FAIL
              END-IF
              IF JW-FAIL = 0
                 MOVE JW-DIR(1:JW-DIRLEN) TO JW-BLOBPATH(1:JW-DIRLEN)
                 STRING "/blobs/" JW-SHA DELIMITED BY SIZE
                   INTO JW-BLOBPATH(JW-DIRLEN + 1:71)
                 END-STRING
                 COMPUTE JW-BLOBPATHLEN = JW-DIRLEN + 71
                 CALL "sp_write_file" USING JW-BLOBPATH
                   JW-BLOBPATHLEN JW-STAMPED JW-STAMPEDLEN JW-MODE
                   RETURNING JW-RC
                 IF JW-RC NOT = 0
                    MOVE "cannot write blob" TO JW-ERRMSG
                    MOVE 1 TO JW-FAIL
                 END-IF
              END-IF
              IF JW-FAIL = 0
                 MOVE JW-STAMPEDLEN TO JW-FMT-D
                 MOVE JW-FMT-D TO JW-FMT-X
                 MOVE FUNCTION TRIM(JW-FMT-X) TO JW-FMT-X
                 MOVE 0 TO JW-N
                 PERFORM VARYING JW-I FROM 1 BY 1 UNTIL JW-I > 18
                    IF JW-FMT-X(JW-I:1) = SPACE
                       EXIT PERFORM
                    END-IF
                    ADD 1 TO JW-N
                 END-PERFORM
                 MOVE SPACES TO JW-REF
                 STRING '{"blob":"' JW-SHA '","len":'
                   JW-FMT-X(1:JW-N) '}'
                   DELIMITED BY SIZE INTO JW-REF
                 END-STRING
                 MOVE 0 TO JW-REFLEN
                 PERFORM VARYING JW-I FROM 256 BY -1 UNTIL JW-I < 1
                    IF JW-REF(JW-I:1) NOT = SPACE
                       MOVE JW-I TO JW-REFLEN
                       EXIT PERFORM
                    END-IF
                 END-PERFORM
                 MOVE JW-REF(1:JW-REFLEN)
                   TO JW-FRAMEPAY(1:JW-REFLEN)
                 MOVE JW-REFLEN TO JW-FRAMEPAYLEN
              END-IF
           ELSE
              MOVE JW-STAMPED(1:JW-STAMPEDLEN)
                TO JW-FRAMEPAY(1:JW-STAMPEDLEN)
              MOVE JW-STAMPEDLEN TO JW-FRAMEPAYLEN
           END-IF
           IF JW-FAIL = 1
              PERFORM JW-UNLOCK
              MOVE JW-ERRMSG TO L-ERR
              GOBACK
           END-IF
      * Compute the frame hash and write the frame.
           ADD 1 TO JW-COUNT GIVING JW-SEQ
           MOVE JW-SEQ TO JW-FMT-D
           MOVE JW-FMT-D TO JW-FMT-X
           MOVE FUNCTION TRIM(JW-FMT-X) TO JW-FMT-X
           MOVE 0 TO JW-N
           PERFORM VARYING JW-I FROM 1 BY 1 UNTIL JW-I > 18
              IF JW-FMT-X(JW-I:1) = SPACE
                 EXIT PERFORM
              END-IF
              ADD 1 TO JW-N
           END-PERFORM
           MOVE SPACES TO JW-PREFIX
           STRING "HJNL2|" JW-FMT-X(1:JW-N) "|" JW-PREV "|"
             DELIMITED BY SIZE INTO JW-PREFIX
           END-STRING
           MOVE 0 TO JW-PREFIXLEN
           PERFORM VARYING JW-I FROM 256 BY -1 UNTIL JW-I < 1
              IF JW-PREFIX(JW-I:1) NOT = SPACE
                 MOVE JW-I TO JW-PREFIXLEN
                 EXIT PERFORM
              END-IF
           END-PERFORM
           MOVE 0 TO JW-N
           CALL "sp_sha256" USING JW-PREFIX JW-PREFIXLEN
             JW-FRAMEPAY JW-FRAMEPAYLEN JW-SHA
           MOVE JW-FRAMEPAYLEN TO JW-FMT-D
           MOVE JW-FMT-D TO JW-FMT-X
           MOVE FUNCTION TRIM(JW-FMT-X) TO JW-FMT-X
           MOVE 0 TO JW-N
           PERFORM VARYING JW-I FROM 1 BY 1 UNTIL JW-I > 18
              IF JW-FMT-X(JW-I:1) = SPACE
                 EXIT PERFORM
              END-IF
              ADD 1 TO JW-N
           END-PERFORM
           MOVE SPACES TO JW-FRAME
           MOVE "HJNL2 " TO JW-FRAME(1:6)
           MOVE 6 TO JW-FRAMELEN
           MOVE JW-SEQ TO JW-FMT-D
           MOVE JW-FMT-D TO JW-FMT-X
           MOVE FUNCTION TRIM(JW-FMT-X) TO JW-FMT-X
           MOVE 0 TO JW-I
           PERFORM VARYING JW-N FROM 1 BY 1 UNTIL JW-N > 18
              IF JW-FMT-X(JW-N:1) = SPACE
                 EXIT PERFORM
              END-IF
              ADD 1 TO JW-I
           END-PERFORM
           MOVE JW-FMT-X(1:JW-I) TO JW-FRAME(7:JW-I)
           ADD JW-I TO JW-FRAMELEN
           MOVE " " TO JW-FRAME(JW-FRAMELEN + 1:1)
           ADD 1 TO JW-FRAMELEN
           MOVE JW-FRAMEPAYLEN TO JW-FMT-D
           MOVE JW-FMT-D TO JW-FMT-X
           MOVE FUNCTION TRIM(JW-FMT-X) TO JW-FMT-X
           MOVE 0 TO JW-I
           PERFORM VARYING JW-N FROM 1 BY 1 UNTIL JW-N > 18
              IF JW-FMT-X(JW-N:1) = SPACE
                 EXIT PERFORM
              END-IF
              ADD 1 TO JW-I
           END-PERFORM
           MOVE JW-FMT-X(1:JW-I) TO JW-FRAME(JW-FRAMELEN + 1:JW-I)
           ADD JW-I TO JW-FRAMELEN
           MOVE " " TO JW-FRAME(JW-FRAMELEN + 1:1)
           ADD 1 TO JW-FRAMELEN
           MOVE JW-PREV TO JW-FRAME(JW-FRAMELEN + 1:64)
           ADD 64 TO JW-FRAMELEN
           MOVE " " TO JW-FRAME(JW-FRAMELEN + 1:1)
           ADD 1 TO JW-FRAMELEN
           MOVE JW-SHA TO JW-FRAME(JW-FRAMELEN + 1:64)
           ADD 64 TO JW-FRAMELEN
           MOVE X"0A" TO JW-FRAME(JW-FRAMELEN + 1:1)
           ADD 1 TO JW-FRAMELEN
           MOVE JW-FRAMEPAY(1:JW-FRAMEPAYLEN)
             TO JW-FRAME(JW-FRAMELEN + 1:JW-FRAMEPAYLEN)
           ADD JW-FRAMEPAYLEN TO JW-FRAMELEN
           MOVE X"0A" TO JW-FRAME(JW-FRAMELEN + 1:1)
           ADD 1 TO JW-FRAMELEN
           MOVE "END " TO JW-FRAME(JW-FRAMELEN + 1:4)
           ADD 4 TO JW-FRAMELEN
           MOVE JW-SHA TO JW-FRAME(JW-FRAMELEN + 1:64)
           ADD 64 TO JW-FRAMELEN
           MOVE X"0A" TO JW-FRAME(JW-FRAMELEN + 1:1)
           ADD 1 TO JW-FRAMELEN
           CALL "sp_append_file" USING JW-PATH JW-PATHLEN JW-FRAME
             JW-FRAMELEN JW-MODE RETURNING JW-RC
           IF JW-RC NOT = 0
              MOVE "write journal frame failed" TO JW-ERRMSG
              MOVE 1 TO JW-FAIL
           ELSE
              CALL "sp_sync_dir" USING JW-DIR JW-DIRLEN RETURNING JW-RC
           END-IF
           PERFORM JW-UNLOCK
           IF JW-FAIL = 1
              MOVE JW-ERRMSG TO L-ERR
           ELSE
              MOVE JW-SHA TO L-SHA
           END-IF
           GOBACK.

       JW-BUILD-PATHS.
           IF JW-DIRLEN + 13 > 4096
              MOVE "path too long" TO JW-ERRMSG
              MOVE 1 TO JW-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE JW-DIR(1:JW-DIRLEN) TO JW-PATH(1:JW-DIRLEN)
           STRING "/journal.hlog" DELIMITED BY SIZE
             INTO JW-PATH(JW-DIRLEN + 1:13)
           END-STRING
           COMPUTE JW-PATHLEN = JW-DIRLEN + 13
           MOVE JW-DIR(1:JW-DIRLEN) TO JW-LOCKPATH(1:JW-DIRLEN)
           STRING "/writer.lock" DELIMITED BY SIZE
             INTO JW-LOCKPATH(JW-DIRLEN + 1:12)
           END-STRING
           COMPUTE JW-LOCKPATHLEN = JW-DIRLEN + 12
           MOVE JW-DIR(1:JW-DIRLEN) TO JW-BLOBDIR(1:JW-DIRLEN)
           STRING "/blobs" DELIMITED BY SIZE
             INTO JW-BLOBDIR(JW-DIRLEN + 1:6)
           END-STRING
           COMPUTE JW-BLOBDIRLEN = JW-DIRLEN + 6
           EXIT.

       JW-UNLOCK.
           IF JW-FD >= 0
              CALL "sp_close" USING JW-FD RETURNING JW-RC
              MOVE -1 TO JW-FD
           END-IF
           EXIT.

       JW-FMT.
           MOVE JW-N TO JW-FMT-D
           MOVE JW-FMT-D TO JW-FMT-X
           EXIT.

       END PROGRAM JOURNAL-WRITE.
