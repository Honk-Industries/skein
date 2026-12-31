       IDENTIFICATION DIVISION.
       PROGRAM-ID. RECOVER-PROBE.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 ARG PIC X(4096).
       01 ARGLEN PIC S9(9) COMP-5.
       01 REMOVED PIC S9(18) COMP-5.
       01 ERRBUF PIC X(512).
       01 REM-FMT PIC Z(18)9.
       01 I PIC S9(9) COMP-5.
       PROCEDURE DIVISION.
           ACCEPT ARG FROM COMMAND-LINE
           MOVE 0 TO ARGLEN
           PERFORM VARYING I FROM 4096 BY -1 UNTIL I < 1
              IF ARG(I:1) NOT = SPACE
                 MOVE I TO ARGLEN
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF ARGLEN = 0
              ACCEPT ARG FROM ENVIRONMENT "JOURNAL_DIR"
              MOVE 0 TO ARGLEN
              PERFORM VARYING I FROM 4096 BY -1 UNTIL I < 1
                 IF ARG(I:1) NOT = SPACE
                    MOVE I TO ARGLEN
                    EXIT PERFORM
                 END-IF
              END-PERFORM
           END-IF
           CALL "JOURNAL-RECOVER" USING ARG ARGLEN REMOVED ERRBUF
           IF ERRBUF NOT = SPACES
              DISPLAY "ERR " FUNCTION TRIM(ERRBUF)
           ELSE
              MOVE REMOVED TO REM-FMT
              DISPLAY "OK " FUNCTION TRIM(REM-FMT)
           END-IF
           STOP RUN.
