       IDENTIFICATION DIVISION.
       PROGRAM-ID. DELEGATE-PREPARE-PROBE.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 ARG PIC X(4096).
       01 ARGLEN PIC S9(9) COMP-5.
       01 SPEC PIC X(4194304).
       01 SPECLEN PIC S9(9) COMP-5.
       01 SPECMAX PIC S9(9) COMP-5 VALUE 4194304.
       01 RC PIC S9(9) COMP-5.
       01 ROOT PIC S9(9) COMP-5.
       01 CHILD PIC S9(9) COMP-5.
       01 KEYBUF PIC X(256).
       01 KEYLEN PIC S9(9) COMP-5.
       01 JERR PIC X(32).
       01 JERRPOS PIC S9(9) COMP-5.
       01 TYPEB PIC S9(9) COMP-5.
       01 OK PIC S9(9) COMP-5.
       01 VAL PIC S9(18) COMP-5.
       01 I PIC S9(9) COMP-5.
       01 CONFIG PIC X(4096).
       01 CONFIGLEN PIC S9(9) COMP-5.
       01 ROLE PIC X(256).
       01 ROLELEN PIC S9(9) COMP-5.
       01 ROUTE PIC X(256).
       01 ROUTELEN PIC S9(9) COMP-5.
       01 HEREB PIC X(4096).
       01 HERELEN PIC S9(9) COMP-5.
       01 LEADB PIC X(4096).
       01 LEADLEN PIC S9(9) COMP-5.
       01 REQUESTS PIC S9(9) COMP-5.
       01 SEARCHES PIC S9(9) COMP-5.
       01 LEFTMS PIC S9(18) COMP-5.
       01 ACCEPT-FLAG PIC S9(4) COMP-5.
       01 BYUSER PIC S9(4) COMP-5.
       01 ARGS PIC X(4194304).
       01 ARGSLEN PIC S9(9) COMP-5.
       01 SETTINGS PIC X(4194304).
       01 SETTINGSMAX PIC S9(9) COMP-5 VALUE 4194304.
       01 SETTINGSLEN PIC S9(9) COMP-5.
       01 ROUTE-OUT PIC X(256).
       01 ROUTE-OUTMAX PIC S9(9) COMP-5 VALUE 256.
       01 ROUTE-OUTLEN PIC S9(9) COMP-5.
       01 JOBS PIC X(4194304).
       01 JOBSMAX PIC S9(9) COMP-5 VALUE 4194304.
       01 JOBSLEN PIC S9(9) COMP-5.
       01 ERRBUF PIC X(512).
       01 WORKERMODE PIC X(16).
       PROCEDURE DIVISION.
           ACCEPT ARG FROM COMMAND-LINE
           PERFORM TRIM-ARG
           IF ARGLEN = 0
              ACCEPT ARG FROM ENVIRONMENT "DELEGATE_PREPARE_SPEC"
              PERFORM TRIM-ARG
           END-IF
           IF ARGLEN = 0
              DISPLAY "ERR missing spec path"
              STOP RUN
           END-IF
           CALL "sp_read_file" USING ARG ARGLEN SPEC SPECMAX SPECLEN
             RETURNING RC
           IF RC NOT = 0
              DISPLAY "ERR cannot read spec"
              STOP RUN
           END-IF
           CALL "JSON-PARSE" USING SPEC SPECLEN ROOT JERR JERRPOS
           IF ROOT = 0
              DISPLAY "ERR invalid spec JSON"
              STOP RUN
           END-IF
           MOVE SPACES TO CONFIG ROLE ROUTE HEREB LEADB ARGS
             SETTINGS JOBS ERRBUF
           MOVE 0 TO CONFIGLEN ROLELEN ROUTELEN HERELEN LEADLEN
             ARGSLEN REQUESTS SEARCHES LEFTMS ACCEPT-FLAG BYUSER
           PERFORM GET-STR-CONFIG
           PERFORM GET-STR-ROLE
           PERFORM GET-STR-ROUTE
           PERFORM GET-STR-HERE
           PERFORM GET-STR-LEAD
           PERFORM GET-STR-ARGS
           PERFORM GET-INT-REQUESTS
           PERFORM GET-INT-SEARCHES
           PERFORM GET-INT-LEFTMS
           PERFORM GET-BOOL-ACCEPT
           PERFORM GET-BOOL-BYUSER
           CALL "ROLE-SETTINGS" USING CONFIG CONFIGLEN ROLE ROLELEN
             ROUTE ROUTELEN HEREB HERELEN
             SETTINGS SETTINGSMAX SETTINGSLEN ROUTE-OUT
             ROUTE-OUTMAX ROUTE-OUTLEN ERRBUF
           IF ERRBUF NOT = SPACES
              DISPLAY "ERR " FUNCTION TRIM(ERRBUF)
              STOP RUN
           END-IF
           MOVE SPACES TO WORKERMODE
           ACCEPT WORKERMODE FROM ENVIRONMENT
             "DELEGATE_PREPARE_WORKER"
           IF WORKERMODE = SPACES
              CALL "DELEGATE-PREPARE" USING
                SETTINGS SETTINGSLEN
                LEADB LEADLEN REQUESTS SEARCHES
                LEFTMS ACCEPT-FLAG BYUSER
                ARGS ARGSLEN JOBS JOBSMAX JOBSLEN ERRBUF
           ELSE
              CALL "DELEGATE-PREPARE-WORKER" USING
                SETTINGS SETTINGSLEN
                LEADB LEADLEN REQUESTS SEARCHES
                LEFTMS ACCEPT-FLAG BYUSER
                ARGS ARGSLEN JOBS JOBSMAX JOBSLEN ERRBUF
           END-IF
           IF ERRBUF NOT = SPACES
              DISPLAY "ERR " FUNCTION TRIM(ERRBUF)
              STOP RUN
           END-IF
           DISPLAY "OK"
           IF JOBSLEN > 0
              DISPLAY JOBS(1:JOBSLEN)
           END-IF
           STOP RUN.
       TRIM-ARG.
           MOVE 0 TO ARGLEN
           PERFORM VARYING I FROM 4096 BY -1 UNTIL I < 1 OR
              ARG(I:1) NOT = SPACE
              CONTINUE
           END-PERFORM
           MOVE I TO ARGLEN.
       FIND-KEY.
           CALL "JSON-FIND" USING ROOT KEYBUF KEYLEN CHILD
           EXIT.
       GET-STR-CONFIG.
           MOVE "config" TO KEYBUF MOVE 6 TO KEYLEN
           PERFORM FIND-KEY
           IF CHILD > 0
              CALL "JSON-GET-STRING" USING CHILD CONFIG 4096
                CONFIGLEN JERR
           END-IF.
       GET-STR-ROLE.
           MOVE "role" TO KEYBUF MOVE 4 TO KEYLEN
           PERFORM FIND-KEY
           IF CHILD > 0
              CALL "JSON-GET-STRING" USING CHILD ROLE 256 ROLELEN JERR
           END-IF.
       GET-STR-ROUTE.
           MOVE "route" TO KEYBUF MOVE 5 TO KEYLEN
           PERFORM FIND-KEY
           IF CHILD > 0
              CALL "JSON-TYPE" USING CHILD TYPEB
              IF TYPEB = 3
                 CALL "JSON-GET-STRING" USING CHILD ROUTE 256
                   ROUTELEN JERR
              END-IF
           END-IF.
       GET-STR-HERE.
           MOVE "here" TO KEYBUF MOVE 4 TO KEYLEN
           PERFORM FIND-KEY
           IF CHILD > 0
              CALL "JSON-GET-STRING" USING CHILD HEREB 4096
                HERELEN JERR
           END-IF.
       GET-STR-LEAD.
           MOVE "lead" TO KEYBUF MOVE 4 TO KEYLEN
           PERFORM FIND-KEY
           IF CHILD > 0
              CALL "JSON-GET-STRING" USING CHILD LEADB 4096
                LEADLEN JERR
           END-IF.
       GET-STR-ARGS.
           MOVE "arguments" TO KEYBUF MOVE 9 TO KEYLEN
           PERFORM FIND-KEY
           IF CHILD > 0
              CALL "JSON-GET-STRING" USING CHILD ARGS 4194304
                ARGSLEN JERR
           END-IF.
       GET-INT-REQUESTS.
           MOVE "requests" TO KEYBUF MOVE 8 TO KEYLEN
           PERFORM FIND-KEY
           IF CHILD > 0
              CALL "JSON-GET-INT" USING CHILD VAL OK
              IF OK = 1
                 MOVE VAL TO REQUESTS
              END-IF
           END-IF.
       GET-INT-SEARCHES.
           MOVE "searches" TO KEYBUF MOVE 8 TO KEYLEN
           PERFORM FIND-KEY
           IF CHILD > 0
              CALL "JSON-GET-INT" USING CHILD VAL OK
              IF OK = 1
                 MOVE VAL TO SEARCHES
              END-IF
           END-IF.
       GET-INT-LEFTMS.
           MOVE "left_ms" TO KEYBUF MOVE 7 TO KEYLEN
           PERFORM FIND-KEY
           IF CHILD > 0
              CALL "JSON-GET-INT" USING CHILD VAL OK
              IF OK = 1
                 MOVE VAL TO LEFTMS
              END-IF
           END-IF.
       GET-BOOL-ACCEPT.
           MOVE "accept_unknown_cost" TO KEYBUF MOVE 19 TO KEYLEN
           PERFORM FIND-KEY
           IF CHILD > 0
              CALL "JSON-GET-BOOL" USING CHILD VAL OK
              IF OK = 1
                 MOVE VAL TO ACCEPT-FLAG
              END-IF
           END-IF.
       GET-BOOL-BYUSER.
           MOVE "by_user" TO KEYBUF MOVE 7 TO KEYLEN
           PERFORM FIND-KEY
           IF CHILD > 0
              CALL "JSON-GET-BOOL" USING CHILD VAL OK
              IF OK = 1
                 MOVE VAL TO BYUSER
              END-IF
           END-IF.
       END PROGRAM DELEGATE-PREPARE-PROBE.
