       IDENTIFICATION DIVISION.
       PROGRAM-ID. HISTORY-PROBE.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 ARG PIC X(4096).
       01 ARGLEN PIC S9(9) COMP-5.
       01 SYSPATH PIC X(4096).
       01 SYSPATHLEN PIC S9(9) COMP-5.
       01 SYSTEMBUF PIC X(1048576).
       01 SYSTEMLEN PIC S9(9) COMP-5.
       01 SYSTEMPRESENT PIC S9(4) COMP-5.
       01 LASTPATH PIC X(4096).
       01 LASTPATHLEN PIC S9(9) COMP-5.
       01 LASTBUF PIC X(1048576).
       01 LASTLEN PIC S9(9) COMP-5.
       01 LASTPRESENT PIC S9(4) COMP-5.
       01 OUTBUF PIC X(4194304).
       01 OUTLEN PIC S9(9) COMP-5.
       01 OUTMAX PIC S9(9) COMP-5.
       01 ERRBUF PIC X(512).
       01 I PIC S9(9) COMP-5.
       01 RC PIC S9(9) COMP-5.
       01 FSIZE PIC S9(18) COMP-5.
       01 HEXBUF PIC X(2097152).
       01 HEXLEN PIC S9(9) COMP-5.
       01 HEXI PIC S9(9) COMP-5.
       01 HEXCH PIC X.
       01 HEXVAL PIC S9(9) COMP-5.
       01 HEXOK PIC S9(4) COMP-5.
       01 BYTEVAL PIC S9(9) COMP-5.
       PROCEDURE DIVISION.
           ACCEPT ARG FROM ENVIRONMENT "HISTORY_DIR"
           PERFORM VARYING I FROM 4096 BY -1 UNTIL I < 1 OR
              ARG(I:1) NOT = SPACE
              CONTINUE
           END-PERFORM
           MOVE I TO ARGLEN
           ACCEPT SYSPATH FROM ENVIRONMENT "HISTORY_SYSTEM_FILE"
           PERFORM VARYING I FROM 4096 BY -1 UNTIL I < 1 OR
              SYSPATH(I:1) NOT = SPACE
              CONTINUE
           END-PERFORM
           MOVE I TO SYSPATHLEN
           MOVE 0 TO SYSTEMPRESENT SYSTEMLEN
           IF SYSPATHLEN > 0
              MOVE 1 TO SYSTEMPRESENT
              CALL "sp_file_size" USING SYSPATH SYSPATHLEN FSIZE
                RETURNING RC
              IF RC NOT = 0
                 DISPLAY "ERR cannot read system file"
                 STOP RUN
              END-IF
              IF FSIZE > 1048576
                 DISPLAY "ERR system file too large"
                 STOP RUN
              END-IF
              CALL "sp_read_file" USING SYSPATH SYSPATHLEN SYSTEMBUF
                1048576 SYSTEMLEN RETURNING RC
              IF RC NOT = 0
                 DISPLAY "ERR cannot read system file"
                 STOP RUN
              END-IF
           ELSE
              ACCEPT HEXBUF FROM ENVIRONMENT "HISTORY_SYSTEM_HEX"
              PERFORM VARYING I FROM 2097152 BY -1 UNTIL I < 1 OR
                 HEXBUF(I:1) NOT = SPACE
                 CONTINUE
              END-PERFORM
              MOVE I TO HEXLEN
              IF HEXLEN > 0
                 IF FUNCTION MOD(HEXLEN, 2) NOT = 0
                    DISPLAY "ERR invalid HISTORY_SYSTEM_HEX"
                    STOP RUN
                 END-IF
                 MOVE 1 TO SYSTEMPRESENT
                 PERFORM VARYING HEXI FROM 1 BY 2
                    UNTIL HEXI > HEXLEN
                    MOVE HEXBUF(HEXI:1) TO HEXCH
                    PERFORM HP-HEX-NIBBLE
                    IF HEXOK NOT = 1
                       DISPLAY "ERR invalid HISTORY_SYSTEM_HEX"
                       STOP RUN
                    END-IF
                    MOVE HEXVAL TO BYTEVAL
                    MOVE HEXBUF(HEXI + 1:1) TO HEXCH
                    PERFORM HP-HEX-NIBBLE
                    IF HEXOK NOT = 1
                       DISPLAY "ERR invalid HISTORY_SYSTEM_HEX"
                       STOP RUN
                    END-IF
                    COMPUTE BYTEVAL = BYTEVAL * 16 + HEXVAL
                    ADD 1 TO SYSTEMLEN
                    MOVE FUNCTION CHAR(BYTEVAL + 1)
                      TO SYSTEMBUF(SYSTEMLEN:1)
                 END-PERFORM
              ELSE
                 ACCEPT SYSTEMBUF FROM ENVIRONMENT "HISTORY_SYSTEM"
                 PERFORM VARYING I FROM 1048576 BY -1 UNTIL I < 1 OR
                    SYSTEMBUF(I:1) NOT = SPACE
                    CONTINUE
                 END-PERFORM
                 MOVE I TO SYSTEMLEN
                 IF SYSTEMLEN > 0
                    MOVE 1 TO SYSTEMPRESENT
                 END-IF
              END-IF
           END-IF
           MOVE 0 TO LASTPRESENT LASTLEN
           ACCEPT LASTPATH FROM ENVIRONMENT "HISTORY_LAST_FILE"
           PERFORM VARYING I FROM 4096 BY -1 UNTIL I < 1 OR
              LASTPATH(I:1) NOT = SPACE
              CONTINUE
           END-PERFORM
           MOVE I TO LASTPATHLEN
           IF LASTPATHLEN > 0
              MOVE 1 TO LASTPRESENT
              CALL "sp_file_size" USING LASTPATH LASTPATHLEN FSIZE
                RETURNING RC
              IF RC NOT = 0
                 DISPLAY "ERR cannot read last file"
                 STOP RUN
              END-IF
              IF FSIZE > 1048576
                 DISPLAY "ERR last file too large"
                 STOP RUN
              END-IF
              CALL "sp_read_file" USING LASTPATH LASTPATHLEN LASTBUF
                1048576 LASTLEN RETURNING RC
              IF RC NOT = 0
                 DISPLAY "ERR cannot read last file"
                 STOP RUN
              END-IF
           ELSE
              ACCEPT LASTBUF FROM ENVIRONMENT "HISTORY_LAST"
              PERFORM VARYING I FROM 1048576 BY -1 UNTIL I < 1 OR
                 LASTBUF(I:1) NOT = SPACE
                 CONTINUE
              END-PERFORM
              MOVE I TO LASTLEN
              IF LASTLEN > 0
                 MOVE 1 TO LASTPRESENT
              END-IF
           END-IF
           MOVE 0 TO OUTMAX
           ACCEPT OUTMAX FROM ENVIRONMENT "HISTORY_OUTMAX"
           IF OUTMAX <= 0
              MOVE 4194304 TO OUTMAX
           END-IF
           CALL "HISTORY-RENDER" USING ARG ARGLEN SYSTEMBUF SYSTEMLEN
             SYSTEMPRESENT OUTBUF OUTMAX OUTLEN ERRBUF
             LASTBUF LASTLEN LASTPRESENT
           IF ERRBUF NOT = SPACES
              DISPLAY "ERR " FUNCTION TRIM(ERRBUF)
              STOP RUN
           END-IF
           DISPLAY OUTBUF(1:OUTLEN)
           STOP RUN.

       HP-HEX-NIBBLE.
           MOVE 0 TO HEXVAL HEXOK
           IF HEXCH >= "0" AND HEXCH <= "9"
              COMPUTE HEXVAL = FUNCTION ORD(HEXCH) - 49
              MOVE 1 TO HEXOK
           ELSE
              IF HEXCH >= "a" AND HEXCH <= "f"
                 COMPUTE HEXVAL = FUNCTION ORD(HEXCH) - 88
                 MOVE 1 TO HEXOK
              ELSE
                 IF HEXCH >= "A" AND HEXCH <= "F"
                    COMPUTE HEXVAL = FUNCTION ORD(HEXCH) - 56
                    MOVE 1 TO HEXOK
                 END-IF
              END-IF
           END-IF
           EXIT.
