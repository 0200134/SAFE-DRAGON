with Ada.Containers;
with Ada.Strings.Unbounded;
with Interfaces;
with LLVM_IR;

procedure Test_LLVM_IR is
   use Ada.Strings.Unbounded;
   use type Ada.Containers.Count_Type;
   use type Interfaces.Integer_32;

   Source : constant String :=
     "define i32 @answer() {" & ASCII.LF
     & "entry:" & ASCII.LF
     & "ret i32 -42" & ASCII.LF
     & "}" & ASCII.LF
     & "define void @nothing() {" & ASCII.LF
     & "entry:" & ASCII.LF
     & "ret void" & ASCII.LF
     & "}";
   Parsed : constant LLVM_IR.Module_Info := LLVM_IR.Parse_Module (Source);
begin
   pragma Assert (Parsed.Functions.Length = 2);
   pragma Assert
     (To_String (Parsed.Functions.Element (1).Name) = "answer");
   pragma Assert (Parsed.Functions.Element (1).Return_Value = -42);
   pragma Assert
     (not Parsed.Functions.Element (2).Has_Return_Value);

   begin
      declare
         Invalid : constant LLVM_IR.Module_Info :=
           LLVM_IR.Parse_Module
             ("define i32 @large() {" & ASCII.LF
              & "entry:" & ASCII.LF
              & "ret i32 2147483648" & ASCII.LF
              & "}");
      begin
         pragma Unreferenced (Invalid);
         raise Program_Error with "out-of-range i32 constant was accepted";
      end;
   exception
      when LLVM_IR.Parse_Error =>
         null;
   end;
end Test_LLVM_IR;
