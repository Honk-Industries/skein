       IDENTIFICATION DIVISION.
       PROGRAM-ID. JOURNAL-WRITE-PROBE.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 DIRBUF PIC X(4096).
       01 DIRLEN PIC S9(9) COMP-5.
       01 FILEBUF PIC X(4096).
       01 FILELEN PIC S9(9) COMP-5.
       01 PAYLOAD PIC X(4194304).
       01 PLEN PIC S9(9) COMP-5.
       01 PMAX PIC S9(9) COMP-5 VALUE 4194304.
       01 SHA PIC X(64).
       01 ERRBUF PIC X(512).
       01 I PIC S9(9) COMP-5.
       01 RC PIC S9(9) COMP-5.
       PROCEDURE DIVISION.
           ACCEPT DIRBUF FROM ENVIRONMENT "JOURNAL_DIR"
           MOVE 0 TO DIRLEN
           PERFORM VARYING I FROM 4096 BY -1 UNTIL I < 1
              IF DIRBUF(I:1) NOT = SPACE
                 MOVE I TO DIRLEN
                 EXIT PERFORM
              END-IF
           END-PERFORM
           ACCEPT FILEBUF FROM ENVIRONMENT "JOURNAL_PAYLOAD"
           MOVE 0 TO FILELEN
           PERFORM VARYING I FROM 4096 BY -1 UNTIL I < 1
              IF FILEBUF(I:1) NOT = SPACE
                 MOVE I TO FILELEN
                 EXIT PERFORM
              END-IF
           END-PERFORM
           CALL "sp_read_file" USING FILEBUF FILELEN PAYLOAD PMAX PLEN
             RETURNING RC
           IF RC NOT = 0
              DISPLAY "ERR cannot read payload"
              STOP RUN
           END-IF
           CALL "JOURNAL-APPEND" USING DIRBUF DIRLEN PAYLOAD PLEN
             SHA ERRBUF
           IF ERRBUF NOT = SPACES
              DISPLAY "ERR " FUNCTION TRIM(ERRBUF)
           ELSE
              DISPLAY "SHA " SHA
           END-IF
           STOP RUN.
