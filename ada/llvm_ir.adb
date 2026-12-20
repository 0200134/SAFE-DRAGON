with Ada.Strings.Unbounded;
with Interfaces;

package body LLVM_IR is
   use Ada.Strings.Unbounded;

   function Trim_Line (Text : String) return String is
      First : Integer := Text'First;
      Last  : Integer := Text'Last;
      function Is_Whitespace (Value : Character) return Boolean is
        (Value = ' ' or else Value = ASCII.HT or else Value = ASCII.CR);
   begin
      while First <= Last and then Is_Whitespace (Text (First)) loop
         First := First + 1;
      end loop;
      while Last >= First and then Is_Whitespace (Text (Last)) loop
         Last := Last - 1;
      end loop;
      if First > Last then
         return "";
      end if;
      return Text (First .. Last);
   end Trim_Line;

   function Is_Signed_Decimal (Text : String) return Boolean is
      Index : Integer := Text'First;
   begin
      if Text'Length = 0 then
         return False;
      end if;
      if Text (Index) = '-' or else Text (Index) = '+' then
         Index := Index + 1;
      end if;
      if Index > Text'Last then
         return False;
      end if;
      while Index <= Text'Last loop
         if Text (Index) not in '0' .. '9' then
            return False;
         end if;
         Index := Index + 1;
      end loop;
      return True;
   end Is_Signed_Decimal;

   function Parse_Module (Source : String) return Module_Info is
      Result       : Module_Info;
      Line_Start   : Integer := Source'First;
      Line_Number  : Positive := 1;
      State        : Natural := 0;
      Current      : Function_Info;
      Current_Name : Unbounded_String;
   begin
      while Line_Start <= Source'Last + 1 loop
         declare
            Line_End : Integer := Line_Start;
         begin
            while Line_End <= Source'Last
              and then Source (Line_End) /= ASCII.LF
            loop
               Line_End := Line_End + 1;
            end loop;

            declare
               Raw_Line : constant String :=
                 (if Line_End > Line_Start
                  then Source (Line_Start .. Line_End - 1)
                  else "");
               Line : constant String := Trim_Line (Raw_Line);
               Name_Start : Integer;
               Open_Paren : Integer;
               Header_End : Integer;
               Return_Type_Text : Unbounded_String;
               Function_Name : Unbounded_String;
            begin
               if Line'Length > 0 and then Line (Line'First) /= ';' then
                  case State is
                     when 0 =>
                        if Line'Length < 16
                          or else Line (Line'First .. Line'First + 6) /= "define "
                          or else Line (Line'Last - 1 .. Line'Last) /= " {"
                        then
                           raise Parse_Error with
                             "line" & Positive'Image (Line_Number)
                             & ": expected function definition";
                        end if;

                        Header_End := Line'Last - 2;
                        Name_Start := Line'First + 7;
                        Open_Paren := Name_Start;
                        while Open_Paren <= Header_End
                          and then Line (Open_Paren) /= '@'
                        loop
                           Open_Paren := Open_Paren + 1;
                        end loop;
                        if Open_Paren > Header_End
                          or else Open_Paren <= Name_Start + 1
                        then
                           raise Parse_Error with
                             "line" & Positive'Image (Line_Number)
                             & ": expected function name";
                        end if;

                        Return_Type_Text := To_Unbounded_String
                          (Line (Name_Start .. Open_Paren - 2));
                        if To_String (Return_Type_Text) = "i32" then
                           Current.Result_Type := I32;
                        elsif To_String (Return_Type_Text) = "void" then
                           Current.Result_Type := Void;
                        else
                           raise Parse_Error with
                             "line" & Positive'Image (Line_Number)
                             & ": supported return types are i32 and void";
                        end if;

                        Open_Paren := Open_Paren + 1;
                        Name_Start := Open_Paren;
                        while Open_Paren <= Header_End
                          and then Line (Open_Paren) /= '('
                        loop
                           Open_Paren := Open_Paren + 1;
                        end loop;
                        if Open_Paren > Header_End
                          or else Open_Paren - Name_Start < 1
                          or else Line (Open_Paren + 1 .. Header_End) /= ")"
                        then
                           raise Parse_Error with
                             "line" & Positive'Image (Line_Number)
                             & ": expected a function name and empty argument list";
                        end if;

                        Function_Name := To_Unbounded_String
                          (Line (Name_Start .. Open_Paren - 1));
                        if not (Element (Function_Name, 1) in 'A' .. 'Z'
                                  or else Element (Function_Name, 1) in 'a' .. 'z'
                                  or else Element (Function_Name, 1) = '_')
                        then
                           raise Parse_Error with
                             "line" & Positive'Image (Line_Number)
                             & ": invalid function name";
                        end if;
                        for Index in 2 .. Length (Function_Name) loop
                           if not (Element (Function_Name, Index) in 'A' .. 'Z'
                                     or else Element (Function_Name, Index) in 'a' .. 'z'
                                     or else Element (Function_Name, Index) in '0' .. '9'
                                     or else Element (Function_Name, Index) = '_')
                           then
                              raise Parse_Error with
                                "line" & Positive'Image (Line_Number)
                                & ": invalid function name";
                           end if;
                        end loop;
                        for Existing of Result.Functions loop
                           if Existing.Name = Function_Name then
                              raise Parse_Error with
                                "line" & Positive'Image (Line_Number)
                                & ": duplicate function name";
                           end if;
                        end loop;
                        Current.Name := Function_Name;
                        State := 1;

                     when 1 =>
                        if Line /= "entry:" then
                           raise Parse_Error with
                             "line" & Positive'Image (Line_Number)
                             & ": expected the single entry: block";
                        end if;
                        State := 2;

                     when 2 =>
                        if Current.Result_Type = Void then
                           if Line /= "ret void" then
                              raise Parse_Error with
                                "line" & Positive'Image (Line_Number)
                                & ": void function must return with ret void";
                           end if;
                           Current.Has_Return_Value := False;
                        else
                           if Line'Length < 9
                             or else Line (Line'First .. Line'First + 7) /= "ret i32 "
                           then
                              raise Parse_Error with
                                "line" & Positive'Image (Line_Number)
                                & ": expected ret i32 and a constant";
                           end if;
                           declare
                              Value_Text : constant String :=
                                Line (Line'First + 8 .. Line'Last);
                           begin
                              if not Is_Signed_Decimal (Value_Text) then
                                 raise Constraint_Error;
                              end if;
                              Current.Return_Value :=
                                Interfaces.Integer_32'Value (Value_Text);
                           exception
                              when Constraint_Error =>
                                 raise Parse_Error with
                                   "line" & Positive'Image (Line_Number)
                                   & ": expected a signed 32-bit integer";
                           end;
                           Current.Has_Return_Value := True;
                        end if;
                        State := 3;

                     when others =>
                        if Line /= "}" then
                           raise Parse_Error with
                             "line" & Positive'Image (Line_Number)
                             & ": expected } after return instruction";
                        end if;
                        Result.Functions.Append (Current);
                        State := 0;
                  end case;
               end if;
            end;

            if Line_End > Source'Last then
               exit;
            end if;
            Line_Start := Line_End + 1;
            Line_Number := Line_Number + 1;
         end;
      end loop;

      if State /= 0 then
         raise Parse_Error with
           "line" & Positive'Image (Line_Number) & ": incomplete function definition";
      end if;
      return Result;
   end Parse_Module;
end LLVM_IR;
