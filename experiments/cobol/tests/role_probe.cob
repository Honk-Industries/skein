       IDENTIFICATION DIVISION.
       PROGRAM-ID. ROLE-PROBE.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 PMODE PIC X(16).
       01 PMODE-LEN PIC S9(9) COMP-5.
       01 CFG PIC X(4096).
       01 CFGLEN PIC S9(9) COMP-5.
       01 RNAME PIC X(256).
       01 RNAMELEN PIC S9(9) COMP-5.
       01 RWHAT PIC X(64).
       01 RWHATLEN PIC S9(9) COMP-5.
       01 HEREB PIC X(4096).
       01 HERELEN PIC S9(9) COMP-5.
       01 OUTBUF PIC X(1048576).
       01 OUTMAX PIC S9(9) COMP-5 VALUE 1048576.
       01 OUTLEN PIC S9(9) COMP-5.
       01 PROMPT-BUF PIC X(4096).
       01 PROMPT-MAX PIC S9(9) COMP-5 VALUE 4096.
       01 PROMPT-LEN PIC S9(9) COMP-5.
       01 ERRBUF PIC X(512).
       01 I PIC S9(9) COMP-5.
       01 J PIC S9(9) COMP-5.
       01 PCH PIC X.
       01 PORD PIC S9(9) COMP-5.
       01 HEX PIC X(16384).
       01 HEXLEN PIC S9(9) COMP-5.
       01 HEXCH PIC X.
       01 HEXMAP PIC X(16) VALUE "0123456789abcdef".
       01 HEXD PIC S9(9) COMP-5.
       PROCEDURE DIVISION.
           MOVE SPACES TO PMODE
           ACCEPT PMODE FROM ENVIRONMENT "ROLE_MODE"
           PERFORM TRIM-PMODE
           IF PMODE-LEN = 0
              MOVE "OPEN" TO PMODE
              MOVE 4 TO PMODE-LEN
           END-IF
           MOVE SPACES TO CFG RNAME RWHAT HEREB
           MOVE 0 TO CFGLEN RNAMELEN RWHATLEN HERELEN
           ACCEPT CFG FROM ENVIRONMENT "ROLE_CONFIG"
           ACCEPT RNAME FROM ENVIRONMENT "ROLE_NAME"
           ACCEPT RWHAT FROM ENVIRONMENT "ROLE_WHAT"
           ACCEPT HEREB FROM ENVIRONMENT "ROLE_HERE"
           PERFORM TRIM-CFG
           PERFORM TRIM-NAME
           PERFORM TRIM-WHAT
           PERFORM TRIM-HERE
           IF PMODE(1:PMODE-LEN) = "CHECK"
              CALL "ROLE-CHECK-NAME" USING RWHAT RWHATLEN RNAME
                RNAMELEN ERRBUF
              IF ERRBUF NOT = SPACES
                 DISPLAY "ERR " FUNCTION TRIM(ERRBUF)
              ELSE
                 DISPLAY "OK"
              END-IF
              STOP RUN
           END-IF
           IF PMODE(1:PMODE-LEN) = "PROMPT"
              CALL "ROLE-BUILT-IN-PROMPT" USING RNAME RNAMELEN
                PROMPT-BUF PROMPT-MAX PROMPT-LEN ERRBUF
              IF ERRBUF NOT = SPACES
                 DISPLAY "ERR " FUNCTION TRIM(ERRBUF)
              ELSE
                 MOVE SPACES TO HEX
                 MOVE 0 TO HEXLEN
                 PERFORM VARYING I FROM 1 BY 1 UNTIL I > PROMPT-LEN
                    MOVE PROMPT-BUF(I:1) TO PCH
                    MOVE FUNCTION ORD(PCH) TO PORD
                    SUBTRACT 1 FROM PORD
                    DIVIDE PORD BY 16 GIVING HEXD REMAINDER PORD
                    MOVE HEXMAP(HEXD + 1:1) TO HEXCH
                    ADD 1 TO HEXLEN
                    MOVE HEXCH TO HEX(HEXLEN:1)
                    MOVE HEXMAP(PORD + 1:1) TO HEXCH
                    ADD 1 TO HEXLEN
                    MOVE HEXCH TO HEX(HEXLEN:1)
                 END-PERFORM
                 DISPLAY "OK " PROMPT-LEN " " HEX(1:HEXLEN)
              END-IF
              STOP RUN
           END-IF
           IF PMODE(1:PMODE-LEN) = "LIST"
              CALL "ROLE-LIST" USING CFG CFGLEN HEREB HERELEN
                OUTBUF OUTMAX OUTLEN ERRBUF
           ELSE
              CALL "ROLE-OPEN" USING CFG CFGLEN RNAME RNAMELEN
                HEREB HERELEN OUTBUF OUTMAX OUTLEN ERRBUF
           END-IF
           IF ERRBUF NOT = SPACES
              DISPLAY "ERR " FUNCTION TRIM(ERRBUF)
              STOP RUN
           END-IF
           DISPLAY "OK"
           IF OUTLEN > 0
              DISPLAY OUTBUF(1:OUTLEN)
           END-IF
           STOP RUN.
       TRIM-PMODE.
           MOVE 0 TO PMODE-LEN
           PERFORM VARYING I FROM 16 BY -1 UNTIL I < 1 OR
              PMODE(I:1) NOT = SPACE
              CONTINUE
           END-PERFORM
           MOVE I TO PMODE-LEN.
       TRIM-CFG.
           MOVE 0 TO CFGLEN
           PERFORM VARYING I FROM 4096 BY -1 UNTIL I < 1 OR
              CFG(I:1) NOT = SPACE
              CONTINUE
           END-PERFORM
           MOVE I TO CFGLEN.
       TRIM-NAME.
           MOVE 0 TO RNAMELEN
           PERFORM VARYING I FROM 256 BY -1 UNTIL I < 1 OR
              RNAME(I:1) NOT = SPACE
              CONTINUE
           END-PERFORM
           MOVE I TO RNAMELEN.
       TRIM-WHAT.
           MOVE 0 TO RWHATLEN
           PERFORM VARYING I FROM 64 BY -1 UNTIL I < 1 OR
              RWHAT(I:1) NOT = SPACE
              CONTINUE
           END-PERFORM
           MOVE I TO RWHATLEN.
       TRIM-HERE.
           MOVE 0 TO HERELEN
           PERFORM VARYING I FROM 4096 BY -1 UNTIL I < 1 OR
              HEREB(I:1) NOT = SPACE
              CONTINUE
           END-PERFORM
           MOVE I TO HERELEN.
