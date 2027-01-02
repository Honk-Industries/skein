       IDENTIFICATION DIVISION.
       PROGRAM-ID. JSON-PROBE.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 ARG PIC X(1024).
       01 ARGLEN PIC S9(9) COMP-5.
       01 QUERY PIC X(1024).
       01 QLEN PIC S9(9) COMP-5.
       01 IN-TEXT PIC X(4194304).
       01 TLEN PIC S9(9) COMP-5.
       01 ROOT PIC S9(9) COMP-5.
       01 NODE PIC S9(9) COMP-5.
       01 CHILD PIC S9(9) COMP-5.
       01 ERRC PIC X(32).
       01 ERRP PIC S9(9) COMP-5.
       01 LOOKUP-KEY PIC X(256).
       01 KEYLEN PIC S9(9) COMP-5.
       01 OUTBUF PIC X(1048576).
       01 OUTLEN PIC S9(9) COMP-5.
       01 OUTMAX PIC S9(9) COMP-5 VALUE 1048576.
       01 INT-VAL PIC S9(18) COMP-5.
       01 OK PIC S9(9) COMP-5.
       01 CNT PIC S9(9) COMP-5.
       01 IDX PIC S9(9) COMP-5.
       01 RC PIC S9(9) COMP-5.
       01 I PIC S9(9) COMP-5.
       01 MAXBUF PIC S9(9) COMP-5 VALUE 4194304.
       01 FSIZE PIC S9(18) COMP-5.
       01 P-LEN PIC S9(9) COMP-5.
       01 P-START PIC S9(9) COMP-5.
       01 P-DOT PIC S9(9) COMP-5.
       01 P-SEG PIC X(256).
       01 P-SEGLEN PIC S9(9) COMP-5.
       01 P-ISNUM PIC S9(4) COMP-5.
       01 P-HEX PIC X(2097152).
       01 P-HEXLEN PIC S9(9) COMP-5.
       01 P-HEXMAX PIC S9(9) COMP-5 VALUE 2097152.
       PROCEDURE DIVISION.
           ACCEPT ARG FROM COMMAND-LINE
           PERFORM VARYING I FROM 1024 BY -1 UNTIL I < 1 OR
              ARG(I:1) NOT = SPACE
              CONTINUE
           END-PERFORM
           MOVE I TO ARGLEN
           ACCEPT QUERY FROM ENVIRONMENT "JSON_QUERY"
           PERFORM VARYING I FROM 1024 BY -1 UNTIL I < 1 OR
              QUERY(I:1) NOT = SPACE
              CONTINUE
           END-PERFORM
           MOVE I TO QLEN
           CALL "sp_file_size" USING ARG ARGLEN FSIZE RETURNING RC
           IF RC NOT = 0
              DISPLAY "READERR " RC
              STOP RUN
           END-IF
           IF FSIZE > 4194304
              MOVE 4194305 TO TLEN
              CALL "JSON-PARSE" USING IN-TEXT TLEN ROOT ERRC ERRP
              DISPLAY "ERR " FUNCTION TRIM(ERRC) " " ERRP
              STOP RUN
           END-IF
           CALL "sp_read_file" USING ARG ARGLEN IN-TEXT MAXBUF TLEN
             RETURNING RC
           IF RC NOT = 0
              DISPLAY "READERR " RC
              STOP RUN
           END-IF
           CALL "JSON-PARSE" USING IN-TEXT TLEN ROOT ERRC ERRP
           IF ROOT = 0
              DISPLAY "ERR " FUNCTION TRIM(ERRC) " " ERRP
              STOP RUN
           END-IF
           MOVE ROOT TO NODE
           MOVE 1 TO P-START
           PERFORM UNTIL P-START > QLEN
              MOVE QLEN TO P-LEN
              MOVE 0 TO P-DOT
              PERFORM VARYING I FROM P-START BY 1
                 UNTIL I > QLEN
                 IF QUERY(I:1) = "."
                    MOVE I TO P-DOT
                    EXIT PERFORM
                 END-IF
              END-PERFORM
              IF P-DOT = 0
                 COMPUTE P-LEN = QLEN - P-START + 1
              ELSE
                 COMPUTE P-LEN = P-DOT - P-START
              END-IF
              IF P-LEN > 256
                 DISPLAY "ERR segment_too_long 0"
                 STOP RUN
              END-IF
              MOVE QUERY(P-START:P-LEN) TO P-SEG(1:P-LEN)
              MOVE P-LEN TO P-SEGLEN
              MOVE 1 TO P-ISNUM
              PERFORM VARYING I FROM 1 BY 1 UNTIL I > P-SEGLEN
                 IF P-SEG(I:1) < "0" OR P-SEG(I:1) > "9"
                    MOVE 0 TO P-ISNUM
                 END-IF
              END-PERFORM
              CALL "JSON-TYPE" USING NODE OK
              IF OK = 2 AND P-ISNUM = 1
                 MOVE 0 TO IDX
                 PERFORM VARYING I FROM 1 BY 1 UNTIL I > P-SEGLEN
                    COMPUTE IDX = IDX * 10 + FUNCTION ORD(
                       P-SEG(I:1)) - 49
                 END-PERFORM
                 CALL "JSON-ARRAY-AT" USING NODE IDX CHILD
                 IF CHILD = 0
                    DISPLAY "ERR no_such_index 0"
                    STOP RUN
                 END-IF
                 MOVE CHILD TO NODE
              ELSE
                 MOVE P-SEG(1:P-SEGLEN) TO LOOKUP-KEY(1:P-SEGLEN)
                 MOVE P-SEGLEN TO KEYLEN
                 CALL "JSON-FIND" USING NODE LOOKUP-KEY KEYLEN CHILD
                 IF CHILD = 0
                    DISPLAY "ERR no_such_key 0"
                    STOP RUN
                 END-IF
                 MOVE CHILD TO NODE
              END-IF
              IF P-DOT = 0
                 COMPUTE P-START = QLEN + 1
              ELSE
                 COMPUTE P-START = P-DOT + 1
              END-IF
           END-PERFORM
           CALL "JSON-TYPE" USING NODE OK
           EVALUATE OK
              WHEN 1
                 CALL "JSON-OBJECT-COUNT" USING NODE CNT
                 DISPLAY "OBJECT " CNT
              WHEN 2
                 CALL "JSON-ARRAY-COUNT" USING NODE CNT
                 DISPLAY "ARRAY " CNT
              WHEN 3
                 CALL "JSON-GET-STRING" USING NODE OUTBUF OUTMAX
                   OUTLEN ERRC
                 IF FUNCTION TRIM(ERRC) NOT = SPACES
                    DISPLAY "ERR " FUNCTION TRIM(ERRC) " 0"
                    STOP RUN
                 END-IF
                 IF OUTLEN > 0
                    DISPLAY "STRING " OUTLEN " "
                      FUNCTION LOWER-CASE(
                      FUNCTION HEX-OF(OUTBUF(1:OUTLEN)))
                 ELSE
                    DISPLAY "STRING 0 "
                 END-IF
              WHEN 4
                 CALL "JSON-GET-INT" USING NODE INT-VAL OK
                 DISPLAY "NUMBER " OK " " INT-VAL
              WHEN 5
                 DISPLAY "TRUE"
              WHEN 6
                 DISPLAY "FALSE"
              WHEN 7
                 DISPLAY "NULL"
              WHEN OTHER
                 DISPLAY "ERR invalid_node 0"
           END-EVALUATE
           STOP RUN.
