       IDENTIFICATION DIVISION.
       PROGRAM-ID. RECOVER.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 RC-DIR PIC X(4096).
       01 RC-DIRLEN PIC S9(9) COMP-5.
       01 RC-PATH PIC X(4096).
       01 RC-PATHLEN PIC S9(9) COMP-5.
       01 RC-V1PATH PIC X(4096).
       01 RC-V1LEN PIC S9(9) COMP-5.
       01 RC-LOCKPATH PIC X(4096).
       01 RC-LOCKLEN PIC S9(9) COMP-5.
       01 RC-EXISTS PIC S9(9) COMP-5.
       01 RC-REGULAR PIC S9(9) COMP-5.
       01 RC-FD PIC S9(9) COMP-5.
       01 RC-FERR PIC S9(9) COMP-5.
       01 RC-RC PIC S9(9) COMP-5.
       01 RC-FAIL PIC S9(4) COMP-5.
       01 RC-ERRMSG PIC X(512).
       01 RC-TAILCODE PIC S9(4) COMP-5.
       01 RC-TAILOFF PIC S9(18) COMP-5.
       01 RC-TAILDETAIL PIC X(512).
       01 RC-READERR PIC X(512).
       01 RC-FSIZE PIC S9(18) COMP-5.
       01 RC-REMOVED PIC S9(18) COMP-5.
       01 RC-TRUNCLEN PIC S9(18) COMP-5.
       01 RC-TRUNCERR PIC S9(9) COMP-5.
       01 RC-N PIC S9(9) COMP-5.
       01 RC-FMT-D PIC Z(17)9.
       01 RC-FMT-X PIC X(18).
       LINKAGE SECTION.
       01 L-DIR PIC X(4096).
       01 L-DIRLEN PIC S9(9) COMP-5.
       01 L-REMOVED PIC S9(18) COMP-5.
       01 L-ERR PIC X(512).
       PROCEDURE DIVISION.
       ENTRY "JOURNAL-RECOVER" USING L-DIR L-DIRLEN L-REMOVED L-ERR.
           MOVE SPACES TO L-ERR RC-ERRMSG RC-READERR RC-TAILDETAIL
           MOVE 0 TO L-REMOVED RC-FAIL RC-TAILCODE RC-TAILOFF
             RC-REMOVED RC-TRUNCERR RC-FSIZE RC-TRUNCLEN
           MOVE -1 TO RC-FD
           IF L-DIRLEN < 0 OR L-DIRLEN > 4096
              MOVE "resource_limit: path too long" TO RC-ERRMSG
              MOVE 1 TO RC-FAIL
           ELSE
              MOVE L-DIR(1:L-DIRLEN) TO RC-DIR(1:L-DIRLEN)
              MOVE L-DIRLEN TO RC-DIRLEN
           END-IF
           IF RC-FAIL = 0
              PERFORM RC-BUILD-PATHS
           END-IF
      * Old format threads are read-only and cannot be recovered.
           IF RC-FAIL = 0
              CALL "sp_file_exists" USING RC-V1PATH RC-V1LEN
                RC-EXISTS RETURNING RC-RC
              IF RC-EXISTS = 1
                 MOVE "this thread uses an old format that is read-only"
                   TO RC-ERRMSG
                 MOVE 1 TO RC-FAIL
              END-IF
           END-IF
           IF RC-FAIL = 0
              CALL "sp_file_is_regular" USING RC-PATH RC-PATHLEN
                RC-REGULAR RETURNING RC-RC
              IF RC-REGULAR NOT = 1
                 MOVE SPACES TO RC-ERRMSG
                 STRING "no journal.hlog in "
                   RC-DIR(1:RC-DIRLEN)
                   DELIMITED BY SIZE INTO RC-ERRMSG
                 END-STRING
                 MOVE 1 TO RC-FAIL
              END-IF
           END-IF
      * Hold the thread writer lock through read and truncation.
           IF RC-FAIL = 0
              CALL "sp_flock_exclusive" USING RC-LOCKPATH
                RC-LOCKLEN RC-FD RC-FERR RETURNING RC-RC
      * -2 means the run lock already covers this path in this process.
              IF RC-FD = -2
                 CONTINUE
              ELSE
                 IF RC-FD < 0
                    IF RC-FERR = 35
                       STRING "writer_locked: another process is using"
                         " this thread" DELIMITED BY SIZE
                         INTO RC-ERRMSG
                       END-STRING
                    ELSE
                       MOVE RC-FERR TO RC-N
                       PERFORM RC-FMT
                       MOVE SPACES TO RC-ERRMSG
                       STRING "flock error: "
                         FUNCTION TRIM(RC-FMT-X)
                         DELIMITED BY SIZE INTO RC-ERRMSG
                       END-STRING
                    END-IF
                    MOVE 1 TO RC-FAIL
                 END-IF
              END-IF
           END-IF
           IF RC-FAIL = 0
              CALL "JOURNAL-READ" USING RC-DIR RC-DIRLEN RC-READERR
                RC-TAILCODE RC-TAILOFF RC-TAILDETAIL
              IF RC-READERR NOT = SPACES
                 MOVE RC-READERR TO RC-ERRMSG
                 MOVE 1 TO RC-FAIL
              ELSE
                 EVALUATE RC-TAILCODE
                    WHEN 0
                       MOVE 0 TO RC-REMOVED
                    WHEN 1
                       PERFORM RC-REPAIR-TORN
                    WHEN 2
                       MOVE SPACES TO RC-ERRMSG
                       STRING "refused_corruption: "
                         FUNCTION TRIM(RC-TAILDETAIL)
                         DELIMITED BY SIZE INTO RC-ERRMSG
                       END-STRING
                       MOVE 1 TO RC-FAIL
                    WHEN OTHER
                       MOVE "refused_corruption: unknown tail"
                         TO RC-ERRMSG
                       MOVE 1 TO RC-FAIL
                 END-EVALUATE
              END-IF
           END-IF
           PERFORM RC-UNLOCK
           IF RC-FAIL = 1
              MOVE 0 TO L-REMOVED
              MOVE RC-ERRMSG TO L-ERR
           ELSE
              MOVE RC-REMOVED TO L-REMOVED
              MOVE SPACES TO L-ERR
           END-IF
           GOBACK.

       RC-BUILD-PATHS.
           IF RC-DIRLEN + 13 > 4096
              MOVE "resource_limit: path too long" TO RC-ERRMSG
              MOVE 1 TO RC-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE RC-DIR(1:RC-DIRLEN) TO RC-PATH(1:RC-DIRLEN)
           STRING "/journal.hlog" DELIMITED BY SIZE
             INTO RC-PATH(RC-DIRLEN + 1:13)
           END-STRING
           COMPUTE RC-PATHLEN = RC-DIRLEN + 13
           MOVE RC-DIR(1:RC-DIRLEN) TO RC-V1PATH(1:RC-DIRLEN)
           STRING "/thread.hlog" DELIMITED BY SIZE
             INTO RC-V1PATH(RC-DIRLEN + 1:12)
           END-STRING
           COMPUTE RC-V1LEN = RC-DIRLEN + 12
           MOVE RC-DIR(1:RC-DIRLEN) TO RC-LOCKPATH(1:RC-DIRLEN)
           STRING "/writer.lock" DELIMITED BY SIZE
             INTO RC-LOCKPATH(RC-DIRLEN + 1:12)
           END-STRING
           COMPUTE RC-LOCKLEN = RC-DIRLEN + 12
           EXIT.

       RC-REPAIR-TORN.
           CALL "sp_file_size" USING RC-PATH RC-PATHLEN RC-FSIZE
             RETURNING RC-RC
           IF RC-RC NOT = 0
              MOVE RC-RC TO RC-N
              PERFORM RC-FMT
              MOVE SPACES TO RC-ERRMSG
              STRING "read journal.hlog: error "
                FUNCTION TRIM(RC-FMT-X)
                DELIMITED BY SIZE INTO RC-ERRMSG
              END-STRING
              MOVE 1 TO RC-FAIL
              EXIT PARAGRAPH
           END-IF
           IF RC-TAILOFF < 0 OR RC-TAILOFF > RC-FSIZE
              MOVE "refused_corruption: torn offset beyond end"
                TO RC-ERRMSG
              MOVE 1 TO RC-FAIL
              EXIT PARAGRAPH
           END-IF
           COMPUTE RC-REMOVED = RC-FSIZE - RC-TAILOFF
           MOVE RC-TAILOFF TO RC-TRUNCLEN
           MOVE 0 TO RC-TRUNCERR
           CALL "sp_truncate_sync" USING RC-PATH RC-PATHLEN
             RC-TRUNCLEN RC-TRUNCERR RETURNING RC-RC
           IF RC-TRUNCERR NOT = 0
              MOVE RC-TRUNCERR TO RC-N
              PERFORM RC-FMT
              MOVE SPACES TO RC-ERRMSG
              STRING "truncate: error "
                FUNCTION TRIM(RC-FMT-X)
                DELIMITED BY SIZE INTO RC-ERRMSG
              END-STRING
              MOVE 1 TO RC-FAIL
              MOVE 0 TO RC-REMOVED
           END-IF
           EXIT.

       RC-UNLOCK.
           IF RC-FD >= 0
              CALL "sp_close" USING RC-FD RETURNING RC-RC
              MOVE -1 TO RC-FD
           END-IF
           EXIT.

       RC-FMT.
           MOVE RC-N TO RC-FMT-D
           MOVE RC-FMT-D TO RC-FMT-X
           EXIT.

       END PROGRAM RECOVER.
