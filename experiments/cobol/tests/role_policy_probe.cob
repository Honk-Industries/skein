       IDENTIFICATION DIVISION.
       PROGRAM-ID. ROLE-POLICY-PROBE.
      * Reads a role-policy spec JSON from the command-line file path or
      * the ROLE_POLICY_SPEC environment variable, calls
      * ROLE-POLICY-RESOLVE, and prints one JSON result object with the same
      * shape as the Rust differential command `role-policy`.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 ARG PIC X(4096).
       01 ARGLEN PIC S9(9) COMP-5.
       01 SPEC-BUF PIC X(4194304).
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
       01 MAX4096 PIC S9(9) COMP-5 VALUE 4096.
       01 MAX256 PIC S9(9) COMP-5 VALUE 256.
       01 MAX32 PIC S9(9) COMP-5 VALUE 32.
       01 MAX1048576 PIC S9(9) COMP-5 VALUE 1048576.
       01 CONFIG PIC X(4096).
       01 CONFIGLEN PIC S9(9) COMP-5.
       01 HEREB PIC X(4096).
       01 HERELEN PIC S9(9) COMP-5.
       01 ROLE PIC X(256).
       01 ROLELEN PIC S9(9) COMP-5.
       01 LEAD-ROLE PIC X(256).
       01 LEAD-ROLELEN PIC S9(9) COMP-5.
       01 ROUTE-NAME PIC X(256).
       01 ROUTE-NAMELEN PIC S9(9) COMP-5.
       01 BILLING PIC X(32).
       01 BILLINGLEN PIC S9(9) COMP-5.
       01 BY-USER PIC S9(4) COMP-5.
       01 ROUTE-EXPLICIT PIC S9(4) COMP-5.
       01 CHANGES PIC S9(4) COMP-5.
       01 REQUESTS PIC S9(9) COMP-5.
       01 TOOLCALLS-PRESENT PIC S9(4) COMP-5.
       01 TOOLCALLS PIC S9(9) COMP-5.
       01 SECONDS PIC S9(9) COMP-5.
       01 SYSTEM-BUF PIC X(1048576).
       01 SYSTEMLEN PIC S9(9) COMP-5.
       01 SYSTEM-PRESENT PIC S9(4) COMP-5.
       01 VIEW-OUT PIC X(1048576).
       01 VIEW-MAX PIC S9(9) COMP-5 VALUE 1048576.
       01 VIEW-LEN PIC S9(9) COMP-5.
       01 SYSTEM-OUT PIC X(1048576).
       01 SYSTEM-MAX PIC S9(9) COMP-5 VALUE 1048576.
       01 SYSTEM-LEN PIC S9(9) COMP-5.
       01 SYSTEM-OUT-PRESENT PIC S9(4) COMP-5.
       01 REQUESTS-OUT PIC S9(9) COMP-5.
       01 TOOLCALLS-OUT PIC S9(9) COMP-5.
       01 WALL-OUT PIC S9(9) COMP-5.
       01 ERRBUF PIC X(512).
       01 OUTBUF PIC X(2097152).
       01 OUTLEN PIC S9(9) COMP-5.
       01 OUTMAX PIC S9(9) COMP-5 VALUE 2097152.
       01 ESCBUF PIC X(2097152).
       01 ESCMAX PIC S9(9) COMP-5 VALUE 2097152.
       01 ESCLEN PIC S9(9) COMP-5.
       01 LIT PIC X(512).
       01 LITLEN PIC S9(9) COMP-5.
       01 TEXT-BUF PIC X(1048576).
       01 TEXT-LEN PIC S9(9) COMP-5.
       01 RAW-BUF PIC X(1048576).
       01 RAW-LEN PIC S9(9) COMP-5.
       01 FMT-VAL PIC S9(18) COMP-5.
       01 FMT-D PIC Z(17)9.
       01 FMT-X PIC X(18).
       01 FMT-OUT PIC X(18).
       01 FMT-LEN PIC S9(9) COMP-5.
       PROCEDURE DIVISION.
           ACCEPT ARG FROM COMMAND-LINE
           PERFORM TRIM-ARG
           IF ARGLEN = 0
              ACCEPT ARG FROM ENVIRONMENT "ROLE_POLICY_SPEC"
              PERFORM TRIM-ARG
           END-IF
           IF ARGLEN = 0
              DISPLAY "ERR missing spec path"
              STOP RUN
           END-IF
           CALL "sp_read_file" USING ARG ARGLEN SPEC-BUF SPECMAX
             SPECLEN RETURNING RC
           IF RC NOT = 0
              DISPLAY "ERR cannot read spec"
              STOP RUN
           END-IF
           CALL "JSON-PARSE" USING SPEC-BUF SPECLEN ROOT JERR
             JERRPOS
           IF ROOT = 0
              DISPLAY "ERR invalid spec JSON"
              STOP RUN
           END-IF
           MOVE SPACES TO CONFIG HEREB ROLE LEAD-ROLE ROUTE-NAME
             BILLING SYSTEM-BUF
           MOVE 0 TO CONFIGLEN HERELEN ROLELEN LEAD-ROLELEN
             ROUTE-NAMELEN BILLINGLEN
           MOVE 0 TO BY-USER ROUTE-EXPLICIT CHANGES REQUESTS
             TOOLCALLS-PRESENT TOOLCALLS SECONDS SYSTEM-PRESENT
             SYSTEMLEN
           MOVE "config" TO KEYBUF
           MOVE 6 TO KEYLEN
           CALL "JSON-FIND" USING ROOT KEYBUF KEYLEN CHILD
           IF CHILD > 0
              CALL "JSON-TYPE" USING CHILD TYPEB
              IF TYPEB = 3
                 CALL "JSON-GET-STRING" USING CHILD CONFIG
                   MAX4096 CONFIGLEN JERR
              END-IF
           END-IF
           MOVE "here" TO KEYBUF
           MOVE 4 TO KEYLEN
           CALL "JSON-FIND" USING ROOT KEYBUF KEYLEN CHILD
           IF CHILD > 0
              CALL "JSON-TYPE" USING CHILD TYPEB
              IF TYPEB = 3
                 CALL "JSON-GET-STRING" USING CHILD HEREB
                   MAX4096 HERELEN JERR
              END-IF
           END-IF
           MOVE "role" TO KEYBUF
           MOVE 4 TO KEYLEN
           CALL "JSON-FIND" USING ROOT KEYBUF KEYLEN CHILD
           IF CHILD > 0
              CALL "JSON-TYPE" USING CHILD TYPEB
              IF TYPEB = 3
                 CALL "JSON-GET-STRING" USING CHILD ROLE
                   MAX256 ROLELEN JERR
              END-IF
           END-IF
           MOVE "lead_role" TO KEYBUF
           MOVE 9 TO KEYLEN
           CALL "JSON-FIND" USING ROOT KEYBUF KEYLEN CHILD
           IF CHILD > 0
              CALL "JSON-TYPE" USING CHILD TYPEB
              IF TYPEB = 3
                 CALL "JSON-GET-STRING" USING CHILD LEAD-ROLE
                   MAX256 LEAD-ROLELEN JERR
              END-IF
           END-IF
           MOVE "route_name" TO KEYBUF
           MOVE 10 TO KEYLEN
           CALL "JSON-FIND" USING ROOT KEYBUF KEYLEN CHILD
           IF CHILD > 0
              CALL "JSON-TYPE" USING CHILD TYPEB
              IF TYPEB = 3
                 CALL "JSON-GET-STRING" USING CHILD ROUTE-NAME
                   MAX256 ROUTE-NAMELEN JERR
              END-IF
           END-IF
           MOVE "billing" TO KEYBUF
           MOVE 7 TO KEYLEN
           CALL "JSON-FIND" USING ROOT KEYBUF KEYLEN CHILD
           IF CHILD > 0
              CALL "JSON-TYPE" USING CHILD TYPEB
              IF TYPEB = 3
                 CALL "JSON-GET-STRING" USING CHILD BILLING
                   MAX32 BILLINGLEN JERR
              END-IF
           END-IF
           MOVE "by_user" TO KEYBUF
           MOVE 7 TO KEYLEN
           CALL "JSON-FIND" USING ROOT KEYBUF KEYLEN CHILD
           IF CHILD > 0
              CALL "JSON-GET-BOOL" USING CHILD VAL OK
              IF OK = 1
                 MOVE VAL TO BY-USER
              END-IF
           END-IF
           MOVE "route_explicit" TO KEYBUF
           MOVE 14 TO KEYLEN
           CALL "JSON-FIND" USING ROOT KEYBUF KEYLEN CHILD
           IF CHILD > 0
              CALL "JSON-GET-BOOL" USING CHILD VAL OK
              IF OK = 1
                 MOVE VAL TO ROUTE-EXPLICIT
              END-IF
           END-IF
           MOVE "changes" TO KEYBUF
           MOVE 7 TO KEYLEN
           CALL "JSON-FIND" USING ROOT KEYBUF KEYLEN CHILD
           IF CHILD > 0
              CALL "JSON-GET-BOOL" USING CHILD VAL OK
              IF OK = 1
                 MOVE VAL TO CHANGES
              END-IF
           END-IF
           MOVE "requests" TO KEYBUF
           MOVE 8 TO KEYLEN
           CALL "JSON-FIND" USING ROOT KEYBUF KEYLEN CHILD
           IF CHILD > 0
              CALL "JSON-GET-INT" USING CHILD VAL OK
              IF OK = 1
                 MOVE VAL TO REQUESTS
              END-IF
           END-IF
           MOVE "tool_calls" TO KEYBUF
           MOVE 10 TO KEYLEN
           CALL "JSON-FIND" USING ROOT KEYBUF KEYLEN CHILD
           IF CHILD > 0
              CALL "JSON-GET-INT" USING CHILD VAL OK
              IF OK = 1
                 MOVE 1 TO TOOLCALLS-PRESENT
                 MOVE VAL TO TOOLCALLS
              END-IF
           END-IF
           MOVE "seconds" TO KEYBUF
           MOVE 7 TO KEYLEN
           CALL "JSON-FIND" USING ROOT KEYBUF KEYLEN CHILD
           IF CHILD > 0
              CALL "JSON-GET-INT" USING CHILD VAL OK
              IF OK = 1
                 MOVE VAL TO SECONDS
              END-IF
           END-IF
           MOVE "system" TO KEYBUF
           MOVE 6 TO KEYLEN
           CALL "JSON-FIND" USING ROOT KEYBUF KEYLEN CHILD
           IF CHILD > 0
              CALL "JSON-TYPE" USING CHILD TYPEB
              IF TYPEB = 3
                 MOVE 1 TO SYSTEM-PRESENT
                 CALL "JSON-GET-STRING" USING CHILD SYSTEM-BUF
                   MAX1048576 SYSTEMLEN JERR
              END-IF
           END-IF
           CALL "ROLE-POLICY-RESOLVE" USING
             CONFIG CONFIGLEN
             HEREB HERELEN
             ROLE ROLELEN
             LEAD-ROLE LEAD-ROLELEN
             ROUTE-NAME ROUTE-NAMELEN
             BILLING BILLINGLEN
             BY-USER
             ROUTE-EXPLICIT
             CHANGES
             REQUESTS
             TOOLCALLS-PRESENT TOOLCALLS
             SECONDS
             SYSTEM-BUF SYSTEMLEN SYSTEM-PRESENT
             VIEW-OUT VIEW-MAX VIEW-LEN
             SYSTEM-OUT SYSTEM-MAX SYSTEM-LEN
             SYSTEM-OUT-PRESENT
             REQUESTS-OUT TOOLCALLS-OUT WALL-OUT
             ERRBUF
           IF ERRBUF NOT = SPACES
              PERFORM OUT-RESET
              MOVE '{"ok":false,"view":null,"system":null,"limits":'
                TO LIT
              PERFORM OUT-LIT
              MOVE '{"max_requests":0,"max_tool_calls":0,'
                TO LIT
              PERFORM OUT-LIT
              MOVE '"max_wall_seconds":0},"error":' TO LIT
              PERFORM OUT-LIT
              MOVE SPACES TO TEXT-BUF
              MOVE 0 TO TEXT-LEN
              PERFORM VARYING I FROM 512 BY -1 UNTIL
                 I < 1 OR ERRBUF(I:1) NOT = SPACE
                 CONTINUE
              END-PERFORM
              MOVE I TO TEXT-LEN
              IF TEXT-LEN > 0
                 MOVE ERRBUF(1:TEXT-LEN)
                   TO TEXT-BUF(1:TEXT-LEN)
              END-IF
              PERFORM OUT-ESC
              MOVE "}" TO LIT
              PERFORM OUT-LIT
              DISPLAY OUTBUF(1:OUTLEN)
              STOP RUN
           END-IF
           PERFORM OUT-RESET
           MOVE '{"ok":true,"view":' TO LIT
           PERFORM OUT-LIT
           IF VIEW-LEN > 0
              MOVE SPACES TO RAW-BUF
              MOVE VIEW-OUT(1:VIEW-LEN)
                TO RAW-BUF(1:VIEW-LEN)
              MOVE VIEW-LEN TO RAW-LEN
              PERFORM OUT-RAW
           ELSE
              MOVE "null" TO LIT
              PERFORM OUT-LIT
           END-IF
           MOVE ',"system":' TO LIT
           PERFORM OUT-LIT
           IF SYSTEM-OUT-PRESENT NOT = 0
              MOVE SPACES TO TEXT-BUF
              IF SYSTEM-LEN > 0
                 MOVE SYSTEM-OUT(1:SYSTEM-LEN)
                   TO TEXT-BUF(1:SYSTEM-LEN)
              END-IF
              MOVE SYSTEM-LEN TO TEXT-LEN
              PERFORM OUT-ESC
           ELSE
              MOVE "null" TO LIT
              PERFORM OUT-LIT
           END-IF
           MOVE ',"limits":{"max_requests":' TO LIT
           PERFORM OUT-LIT
           MOVE REQUESTS-OUT TO FMT-VAL
           PERFORM OUT-NUM
           MOVE ',"max_tool_calls":' TO LIT
           PERFORM OUT-LIT
           MOVE TOOLCALLS-OUT TO FMT-VAL
           PERFORM OUT-NUM
           MOVE ',"max_wall_seconds":' TO LIT
           PERFORM OUT-LIT
           MOVE WALL-OUT TO FMT-VAL
           PERFORM OUT-NUM
           MOVE '},"error":null}' TO LIT
           PERFORM OUT-LIT
           DISPLAY OUTBUF(1:OUTLEN)
           STOP RUN.
       TRIM-ARG.
           MOVE 0 TO ARGLEN
           PERFORM VARYING I FROM 4096 BY -1 UNTIL
              I < 1 OR ARG(I:1) NOT = SPACE
              CONTINUE
           END-PERFORM
           MOVE I TO ARGLEN.
       OUT-RESET.
           MOVE 0 TO OUTLEN.
       OUT-LIT.
           MOVE 0 TO LITLEN
           PERFORM VARYING I FROM 512 BY -1 UNTIL
              I < 1 OR LIT(I:1) NOT = SPACE
              CONTINUE
           END-PERFORM
           MOVE I TO LITLEN
           IF LITLEN > 0
              IF OUTLEN + LITLEN <= OUTMAX
                 MOVE LIT(1:LITLEN)
                   TO OUTBUF(OUTLEN + 1:LITLEN)
                 ADD LITLEN TO OUTLEN
              END-IF
           END-IF.
       OUT-RAW.
           IF RAW-LEN > 0
              IF OUTLEN + RAW-LEN <= OUTMAX
                 MOVE RAW-BUF(1:RAW-LEN)
                   TO OUTBUF(OUTLEN + 1:RAW-LEN)
                 ADD RAW-LEN TO OUTLEN
              END-IF
           END-IF.
       OUT-ESC.
           MOVE 0 TO ESCLEN
           MOVE SPACES TO JERR
           CALL "JSON-ESCAPE" USING TEXT-BUF TEXT-LEN ESCBUF
             ESCMAX ESCLEN JERR
           IF JERR NOT = SPACES
              EXIT PARAGRAPH
           END-IF
           IF OUTLEN + ESCLEN + 2 <= OUTMAX
              MOVE '"' TO OUTBUF(OUTLEN + 1:1)
              ADD 1 TO OUTLEN
              IF ESCLEN > 0
                 MOVE ESCBUF(1:ESCLEN)
                   TO OUTBUF(OUTLEN + 1:ESCLEN)
                 ADD ESCLEN TO OUTLEN
              END-IF
              MOVE '"' TO OUTBUF(OUTLEN + 1:1)
              ADD 1 TO OUTLEN
           END-IF.
       OUT-NUM.
           MOVE FMT-VAL TO FMT-D
           MOVE FMT-D TO FMT-X
           MOVE SPACES TO FMT-OUT
           MOVE 0 TO FMT-LEN
           PERFORM VARYING I FROM 1 BY 1 UNTIL I > 18
              IF FMT-LEN = 0
                 IF FMT-X(I:1) NOT = SPACE
                    ADD 1 TO FMT-LEN
                    MOVE FMT-X(I:1) TO FMT-OUT(FMT-LEN:1)
                 END-IF
              ELSE
                 ADD 1 TO FMT-LEN
                 MOVE FMT-X(I:1) TO FMT-OUT(FMT-LEN:1)
              END-IF
           END-PERFORM
           IF FMT-LEN = 0
              MOVE "0" TO FMT-OUT(1:1)
              MOVE 1 TO FMT-LEN
           END-IF
           MOVE SPACES TO RAW-BUF
           MOVE FMT-OUT(1:FMT-LEN) TO RAW-BUF(1:FMT-LEN)
           MOVE FMT-LEN TO RAW-LEN
           PERFORM OUT-RAW.
